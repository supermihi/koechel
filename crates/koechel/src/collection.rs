//! `collection.sqlite` (D38): a projection of `collection.yaml`
//! ([`collection_file`]), the audio files and MB, rebuilt when its version
//! changes (P4). Here: its inventory layer, the scan that fills it (D49) and
//! the coverage report. Audio files are only ever opened for reading.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail, ensure};
use koechel_api::{Coverage, CoverageCounts, DirectoryCoverage, InventorySettings, Root, ScanError, ScanStatus};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::collection_file::{self, Decisions, Park};
use crate::tags;

const SCHEMA: &str = include_str!("collection.sql");

/// The version of [`SCHEMA`]; a database of another one is rebuilt. Versions
/// 1 to 5 held the user's decisions, which [`export`] moves to the file.
const VERSION: usize = 6;

/// Files per transaction: what an interrupted scan loses at most.
const BATCH: usize = 200;

/// A transaction that will write. It takes the lock at once, waiting for it if
/// necessary: upgrading from a read fails if another connection has written.
/// It also guards writing `collection.yaml`.
pub(crate) fn write(conn: &mut Connection) -> rusqlite::Result<Transaction<'_>> {
    conn.transaction_with_behavior(TransactionBehavior::Immediate)
}

pub struct Collection {
    pub(crate) conn: Connection,
    /// `collection.yaml`.
    file: PathBuf,
    /// Its contents as of opening, or of the last change made here.
    pub(crate) decisions: Decisions,
}

impl Collection {
    /// Open the database, creating or rebuilding it if necessary, and bring
    /// it in line with `collection.yaml` next to it.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let file = collection_file::path(path);
        let mut conn = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(10))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let version = |c: &Connection| c.query_row("PRAGMA user_version", [], |r| r.get::<_, usize>(0));
        if version(&conn)? != VERSION {
            if (1..VERSION).contains(&version(&conn)?) && !file.exists() {
                export(&conn, path, &file)?;
            }
            // Foreign keys would stop dropping tables in any order.
            conn.pragma_update(None, "foreign_keys", false)?;
            let tx = write(&mut conn)?;
            // Again: another connection may have rebuilt it in between.
            if version(&tx)? != VERSION {
                let tables = tx
                    .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")?
                    .query_map([], |r| r.get(0))?
                    .collect::<rusqlite::Result<Vec<String>>>()?;
                for t in tables {
                    tx.execute(&format!("DROP TABLE \"{t}\""), [])?;
                }
                tx.execute_batch(SCHEMA)?;
                tx.pragma_update(None, "user_version", VERSION)?;
            }
            tx.commit()?;
            conn.pragma_update(None, "foreign_keys", true)?;
        }
        let decisions = collection_file::load(&file)?;
        let mut c = Self { conn, file, decisions };
        if c.known_roots()? != c.decisions.roots {
            let tx = write(&mut c.conn)?;
            reconcile(&tx, &c.decisions.roots)?;
            tx.commit()?;
        }
        Ok(c)
    }

    /// The roots the database knows.
    fn known_roots(&self) -> Result<Vec<Root>> {
        let mut stmt = self.conn.prepare("SELECT name, path FROM root ORDER BY name")?;
        let roots = stmt.query_map([], |r| Ok(Root { name: r.get(0)?, path: r.get(1)? }))?;
        Ok(roots.collect::<rusqlite::Result<_>>()?)
    }

    pub fn settings(&self) -> Result<InventorySettings> {
        Ok(InventorySettings { roots: self.decisions.roots.clone() })
    }

    /// Change the decisions by `f` and save them, all under the write lock and
    /// starting from the file as it is now. The inner error is `f`'s; then
    /// nothing changes.
    pub(crate) fn decide<T>(
        &mut self,
        f: impl FnOnce(&mut Decisions) -> std::result::Result<T, String>,
    ) -> Result<std::result::Result<T, String>> {
        let tx = write(&mut self.conn)?;
        let mut d = collection_file::load(&self.file)?;
        let out = match f(&mut d) {
            Ok(out) => out,
            Err(e) => return Ok(Err(e)),
        };
        collection_file::save(&self.file, &d)?;
        reconcile(&tx, &d.roots)?;
        tx.commit()?;
        self.decisions = d;
        Ok(Ok(out))
    }

    /// Replace the settings by those [`canonical`] made of the user's. A root
    /// of a known name with another path is moved: its files and parks follow.
    /// A removed root's files are forgotten, and so are its parks if `force`;
    /// the inner error says which roots hold parks otherwise.
    pub fn set_settings(&mut self, s: &InventorySettings, force: bool) -> Result<std::result::Result<(), String>> {
        self.decide(|d| {
            let removed: Vec<&Root> = d.roots.iter().filter(|r| !s.roots.iter().any(|n| n.name == r.name)).collect();
            let held: Vec<String> = removed
                .iter()
                .filter_map(|r| {
                    let n = d.parks.iter().filter(|p| within(&p.path, &r.path)).count();
                    (n > 0).then(|| format!("{} holds {n} parks", r.name))
                })
                .collect();
            if !held.is_empty() && !force {
                return Err(format!("{}; removing it drops them", held.join(", ")));
            }
            // Parks are kept relative to their roots.
            let mut parks = vec![];
            for p in &d.parks {
                let Some(old) = d.roots.iter().find(|r| within(&p.path, &r.path)) else { continue };
                let Some(new) = s.roots.iter().find(|r| r.name == old.name) else { continue };
                let rest = Path::new(&p.path).strip_prefix(&old.path).map_err(|e| e.to_string())?;
                parks.push(Park { path: normal(&Path::new(&new.path).join(rest).to_string_lossy()), note: p.note.clone() });
            }
            parks.sort_by(|a, b| a.path.cmp(&b.path));
            d.roots = s.roots.clone();
            d.parks = parks;
            Ok(())
        })
    }

    /// The files in scope that could not be read when last scanned.
    pub fn errors(&self) -> Result<Vec<ScanError>> {
        let s = self.settings()?;
        let mut stmt = self
            .conn
            .prepare("SELECT path, error FROM file WHERE error IS NOT NULL AND missing_since IS NULL ORDER BY path")?;
        let all = stmt
            .query_map([], |r| Ok(ScanError { path: r.get(0)?, message: r.get(1)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(all.into_iter().filter(|e| in_scope(&s, &e.path)).collect())
    }

    /// Coverage of the directory `path`, or of everything; `None` if `path` is
    /// not a directory of the inventory.
    pub fn coverage(&self, path: Option<&str>) -> Result<Option<Coverage>> {
        let s = self.settings()?;
        let marks = self.marks()?;
        let path: Option<String> = path.map(normal);
        let path = path.as_deref();
        if path.is_some_and(|p| !in_scope(&s, p)) {
            return Ok(None);
        }
        let mut ids: HashMap<i64, [bool; 4]> = HashMap::new();
        let keys = ID_KEYS.map(|(k, _)| format!("'{k}'")).join(", ");
        let mut stmt = self.conn.prepare(&format!("SELECT file, key, value FROM tag WHERE key IN ({keys})"))?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            if let Some(kind) = identification(&r.get::<_, String>(1)?, &r.get::<_, String>(2)?) {
                ids.entry(r.get(0)?).or_default()[kind as usize] = true;
            }
        }

        let mut total = CoverageCounts::default();
        let mut children: BTreeMap<String, CoverageCounts> = BTreeMap::new();
        if path.is_none() {
            children.extend(s.roots.iter().map(|r| (r.path.clone(), CoverageCounts::default())));
        }
        let mut stmt = self.conn.prepare("SELECT id, path, error IS NOT NULL FROM file WHERE missing_since IS NULL")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let (id, file, error): (i64, String, bool) = (r.get(0)?, r.get(1)?, r.get(2)?);
            if !in_scope(&s, &file) || path.is_some_and(|p| !within(&file, p)) {
                continue;
            }
            let Some(child) = child(&s, path, &file) else { continue };
            let [release, mb_track, mb_recording, disc] = ids.get(&id).copied().unwrap_or_default();
            let parked = marks.parked(&file);
            let child = child.map(|c| children.entry(c).or_default());
            for c in [Some(&mut total), child].into_iter().flatten() {
                c.files += 1;
                if parked {
                    c.parked += 1;
                    continue;
                }
                c.release_id += u64::from(release);
                c.mb_track_id += u64::from(mb_track);
                c.mb_recording_id += u64::from(mb_recording);
                c.disc_id += u64::from(disc);
                c.unidentified += u64::from(!(release || mb_track || mb_recording || disc));
                c.unreadable += u64::from(error);
            }
        }
        if path.is_some_and(|p| total.files == 0 && !is_root(&s, p)) {
            return Ok(None);
        }
        Ok(Some(Coverage {
            path: path.map(str::to_string),
            total,
            children: children.into_iter().map(|(path, counts)| DirectoryCoverage { path, counts }).collect(),
        }))
    }
}

/// SQL: the column `path` is the directory `?1` or lies in it.
const IN_DIR: &str = "(path = ?1 OR substr(path, 1, length(?1) + 1) = ?1 || '/')";

/// Bring the files in line with `roots`: those of a root with another path
/// move there, those of a removed root are forgotten, and so is what lay at
/// a new path before.
fn reconcile(tx: &Transaction, roots: &[Root]) -> Result<()> {
    let old = tx
        .prepare("SELECT name, path FROM root")?
        .query_map([], |r| Ok(Root { name: r.get(0)?, path: r.get(1)? }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let named = |name: &str| roots.iter().find(|r| r.name == name);
    for r in old.iter().filter(|r| named(&r.name).is_none()) {
        purge(tx, &r.path)?;
    }
    // Moved in two steps, so that roots can swap their paths.
    let moved: Vec<(&Root, &Root)> =
        old.iter().filter_map(|o| named(&o.name).filter(|n| n.path != o.path).map(|n| (o, n))).collect();
    let aside = |r: &Root| format!("\u{1}{}", r.name);
    for (o, _) in &moved {
        relocate(tx, &o.path, &aside(o))?;
    }
    for (o, n) in &moved {
        purge(tx, &n.path)?;
        relocate(tx, &aside(o), &n.path)?;
    }
    // Files of no root, e.g. from a root first added and removed by hand.
    for r in roots.iter().filter(|r| !old.iter().any(|o| o.name == r.name)) {
        purge(tx, &r.path)?;
    }
    tx.execute("DELETE FROM root", [])?;
    for r in roots {
        tx.execute("INSERT INTO root (name, path) VALUES (?1, ?2)", [&r.name, &r.path])?;
    }
    Ok(())
}

/// Move the files in the directory `from` to `to`.
fn relocate(tx: &Transaction, from: &str, to: &str) -> Result<()> {
    tx.execute(&format!("UPDATE file SET path = ?2 || substr(path, length(?1) + 1) WHERE {IN_DIR}"), [from, to])?;
    Ok(())
}

/// Delete the files in the directory `dir`, and if there are any, the
/// candidates, which may refer to them.
fn purge(tx: &Transaction, dir: &str) -> Result<()> {
    let files: i64 = tx.query_row(&format!("SELECT count(*) FROM file WHERE {IN_DIR}"), [dir], |r| r.get(0))?;
    if files > 0 {
        tx.execute_batch(
            "DELETE FROM candidate_mb_track; DELETE FROM candidate_release; DELETE FROM candidate; DELETE FROM match_input;",
        )?;
        tx.execute(&format!("DELETE FROM file WHERE {IN_DIR}"), [dir])?;
    }
    Ok(())
}

/// Move the decisions in a database of version 1 to 5 to `file`, and keep a
/// copy of the database next to it. Their marks of unparked paths are dropped:
/// what lies below them is parked now.
fn export(conn: &Connection, db: &Path, file: &Path) -> Result<()> {
    let backup = db.with_extension("sqlite.v5");
    if !backup.exists() {
        conn.execute("VACUUM INTO ?1", [backup.to_string_lossy()])?;
    }
    let has = |table: &str| -> Result<bool> {
        Ok(conn.query_row("SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = ?1", [table], |r| {
            r.get::<_, i64>(0)
        })? > 0)
    };
    let mut d = Decisions::default();
    if has("root")? {
        let mut stmt = conn.prepare("SELECT name, path FROM root ORDER BY name")?;
        d.roots = stmt.query_map([], |r| Ok(Root { name: r.get(0)?, path: r.get(1)? }))?.collect::<rusqlite::Result<_>>()?;
    }
    if has("park")? {
        let mut stmt = conn.prepare("SELECT path, note FROM park WHERE parked ORDER BY path")?;
        let parks = stmt.query_map([], |r| Ok(Park { path: r.get(0)?, note: r.get(1)? }))?;
        // A mark outside the roots counted for nothing.
        d.parks = parks.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().filter(|p| in_roots(&d.roots, &p.path)).collect();
    }
    collection_file::save(file, &d).with_context(|| format!("moving the decisions in {} to the file", db.display()))
}

fn in_roots(roots: &[Root], path: &str) -> bool {
    roots.iter().any(|r| within(path, &r.path))
}

/// The directory of the coverage or progress of `path` that counts `file`: a
/// root for the whole inventory, else a subdirectory of `path`, or none if
/// `file` lies directly in it. `None` if `path` is `file` itself; the caller
/// has checked that `file` is in `path`.
pub(crate) fn child(s: &InventorySettings, path: Option<&str>, file: &str) -> Option<Option<String>> {
    match path {
        None => Some(s.roots.iter().find(|root| within(file, &root.path)).map(|r| r.path.clone())),
        Some(p) => {
            let base = p.trim_end_matches('/');
            let rest = file.strip_prefix(base).and_then(|f| f.strip_prefix('/'))?;
            Some(rest.split_once('/').map(|(dir, _)| format!("{base}/{dir}")))
        }
    }
}

/// `path` without `.` and superfluous slashes, as in the database.
pub(crate) fn normal(path: &str) -> String {
    Path::new(path).components().collect::<PathBuf>().to_string_lossy().into_owned()
}

/// Whether `path` is `dir` or lies in it.
pub(crate) fn within(path: &str, dir: &str) -> bool {
    Path::new(path).starts_with(dir)
}

pub(crate) fn in_scope(s: &InventorySettings, path: &str) -> bool {
    in_roots(&s.roots, path)
}

/// Whether `path` is a root's.
pub(crate) fn is_root(s: &InventorySettings, path: &str) -> bool {
    s.roots.iter().any(|r| r.path == path)
}

/// The settings with canonical paths, sorted by name, or what is wrong with
/// them.
pub fn canonical(roots: &[Root], known: &InventorySettings) -> std::result::Result<InventorySettings, String> {
    let resolve = |p: &String| -> std::result::Result<String, String> {
        let home = || std::env::var("HOME").map_err(|_| format!("{p}: the server has no home directory"));
        let p = &match p.strip_prefix('~') {
            Some("") => home()?,
            Some(rest) if rest.starts_with('/') => format!("{}{rest}", home()?),
            _ => p.clone(),
        };
        if !Path::new(p).is_absolute() {
            return Err(format!("{p}: not an absolute path"));
        }
        let c = Path::new(p).canonicalize().map_err(|e| format!("{p}: {e}"))?;
        if !c.is_dir() {
            return Err(format!("{p}: not a directory"));
        }
        c.into_os_string().into_string().map_err(|_| format!("{p}: not UTF-8"))
    };
    let mut out = vec![];
    for r in roots {
        if r.name.is_empty() || r.name.contains('/') {
            return Err(format!("{:?}: a root's name must not be empty or contain `/`", r.name));
        }
        // An unchanged root need not be available.
        let path = match known.roots.contains(r) {
            true => r.path.clone(),
            false => resolve(&r.path)?,
        };
        out.push(Root { name: r.name.clone(), path });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    collection_file::check_roots(&out)?;
    Ok(InventorySettings { roots: out })
}

// Identification ------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) enum IdKind {
    Release,
    MbTrack,
    MbRecording,
    Disc,
}

/// Which tag holds which ID (docs/reference/musicbrainz.md).
const ID_KEYS: [(&str, IdKind); 20] = {
    use IdKind::*;
    [
        ("musicbrainz_albumid", Release),
        ("txxx:musicbrainz album id", Release),
        ("----:com.apple.itunes:musicbrainz album id", Release),
        ("musicbrainz_releasetrackid", MbTrack),
        ("txxx:musicbrainz release track id", MbTrack),
        ("----:com.apple.itunes:musicbrainz release track id", MbTrack),
        ("musicbrainz_trackid", MbRecording),
        ("musicbrainz_recordingid", MbRecording),
        ("ufid:http://musicbrainz.org", MbRecording),
        ("txxx:musicbrainz_trackid", MbRecording),
        ("txxx:musicbrainz track id", MbRecording),
        ("----:com.apple.itunes:musicbrainz track id", MbRecording),
        ("cddb", Disc),
        ("discid", Disc),
        ("musicbrainz_discid", Disc),
        ("comm:cddb disc id", Disc),
        ("txxx:musicbrainz disc id", Disc),
        ("----:com.apple.itunes:musicbrainz disc id", Disc),
        ("----:com.apple.itunes:itunes_cddb_1", Disc),
        ("txxx:discid", Disc),
    ]
};

/// What a tag identifies, if its value has the form of such an ID.
pub(crate) fn identification(key: &str, value: &str) -> Option<IdKind> {
    let kind = ID_KEYS.iter().find(|(k, _)| *k == key)?.1;
    let value = value.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    let valid = match kind {
        // iTunes appends the disc's offsets to the CDDB ID.
        IdKind::Disc => is_cddb(value.split('+').next().unwrap_or_default()) || is_mb_disc_id(value),
        _ => is_uuid(value),
    };
    valid.then_some(kind)
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
}

fn is_cddb(s: &str) -> bool {
    s.len() == 8 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_mb_disc_id(s: &str) -> bool {
    s.len() == 28 && s.ends_with('-') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

// Scan ----------------------------------------------------------------------

/// The scan of a server process: at most one at a time.
#[derive(Clone)]
pub struct Scanner {
    db: PathBuf,
    status: Arc<Mutex<ScanStatus>>,
}

impl Scanner {
    pub fn new(db: &Path) -> Self {
        Self { db: db.to_path_buf(), status: Arc::default() }
    }

    fn update(&self, f: impl FnOnce(&mut ScanStatus)) {
        f(&mut self.status.lock().unwrap_or_else(|e| e.into_inner()));
    }

    /// The running or last scan, with all errors known.
    pub fn status(&self) -> Result<ScanStatus> {
        let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner()).clone();
        s.errors.extend(Collection::open(&self.db)?.errors()?);
        Ok(s)
    }

    /// Start a scan on a background thread; false if one is running.
    pub fn start(&self, full: bool) -> bool {
        let mut free = false;
        self.update(|s| {
            free = !s.running;
            if free {
                *s = ScanStatus { running: true, ..ScanStatus::default() };
            }
        });
        if free {
            let me = self.clone();
            std::thread::spawn(move || {
                let result = std::panic::catch_unwind(|| me.scan(full)).unwrap_or_else(|_| bail!("the scan crashed"));
                me.update(|s| {
                    s.running = false;
                    s.failure = result.err().map(|e| format!("{e:#}"));
                });
            });
        }
        free
    }

    fn scan(&self, full: bool) -> Result<()> {
        let mut c = Collection::open(&self.db)?;
        let settings = c.settings()?;
        ensure!(!settings.roots.is_empty(), "no directories to scan are set");
        let now = unix_ns(SystemTime::now()) / 1_000_000_000;
        let mut unavailable = vec![];
        for root in &settings.roots {
            if let Err(e) = self.scan_root(&mut c, &settings, &root.path, now, full) {
                // The other roots do not depend on this one.
                unavailable.push(format!("{}: {e:#}", root.name));
            }
        }
        ensure!(unavailable.is_empty(), "{}", unavailable.join("; "));
        Ok(())
    }

    fn scan_root(&self, c: &mut Collection, settings: &InventorySettings, root: &str, now: i64, full: bool) -> Result<()> {
        let mut known: HashMap<String, Known> = HashMap::new();
        {
            let mut stmt = c.conn.prepare("SELECT path, id, size, mtime_ns, missing_since IS NOT NULL FROM file")?;
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                let path: String = r.get(0)?;
                if within(&path, root) {
                    known.insert(path, Known { id: r.get(1)?, size: r.get(2)?, mtime_ns: r.get(3)?, missing: r.get(4)? });
                }
            }
        }
        // An unmounted directory is empty, and its files are not gone.
        let empty = std::fs::read_dir(root).context("not available")?.next().is_none();
        ensure!(!empty || known.values().all(|k| k.missing), "empty although it has known files; is it mounted?");

        let mut walk = Walk::default();
        walk.dir(Path::new(root));
        self.update(|s| {
            s.files += walk.files.len() as u64;
            s.errors.append(&mut walk.errors.clone());
        });

        for batch in walk.files.chunks(BATCH) {
            let reads = batch.iter().map(|p| read(p, &known, full)).collect::<Vec<_>>();
            let tx = write(&mut c.conn)?;
            let mut counts = [0; 4];
            for (path, read) in batch.iter().zip(reads) {
                counts[read.store(&tx, &path.to_string_lossy(), now)? as usize] += 1;
            }
            tx.commit()?;
            self.update(|s| {
                let [added, changed, unchanged, vanished] = counts;
                s.done += batch.len() as u64;
                s.added += added;
                s.changed += changed;
                s.unchanged += unchanged;
                s.removed += vanished;
            });
        }

        // Whatever the walk could not look at is not known to be gone.
        let tx = write(&mut c.conn)?;
        let mut removed = 0;
        let seen: std::collections::HashSet<String> =
            walk.files.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        for (path, k) in &known {
            let unseen = !k.missing && !seen.contains(path) && in_scope(settings, path);
            if unseen && !walk.errors.iter().any(|e| within(path, &e.path)) {
                tx.execute("UPDATE file SET missing_since = ?2 WHERE id = ?1", params![k.id, now])?;
                removed += 1;
            }
        }
        tx.commit()?;
        self.update(|s| s.removed += removed);
        Ok(())
    }
}

struct Known {
    id: i64,
    size: i64,
    mtime_ns: i64,
    missing: bool,
}

/// The audio files below a directory, and the directories that could not be
/// listed. Symlinks are not followed.
#[derive(Default)]
struct Walk {
    files: Vec<PathBuf>,
    errors: Vec<ScanError>,
}

impl Walk {
    fn dir(&mut self, dir: &Path) {
        if let Err(e) = self.entries(dir) {
            self.errors.push(ScanError { path: dir.to_string_lossy().into_owned(), message: e.to_string() });
        }
    }

    fn entries(&mut self, dir: &Path) -> std::io::Result<()> {
        let mut entries = std::fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let (ty, path) = (e.file_type()?, e.path());
            if ty.is_dir() {
                self.dir(&path);
            } else if ty.is_file() && tags::is_audio(&path) {
                self.files.push(path);
            }
        }
        Ok(())
    }
}

/// What looking at a file gave.
enum Read {
    /// Same size and mtime as before.
    Same,
    Content { size: i64, mtime_ns: i64, content: std::result::Result<tags::Content, String> },
    /// Gone since it was listed.
    Vanished,
}

#[derive(Clone, Copy)]
enum Outcome {
    Added,
    Changed,
    Unchanged,
    Vanished,
}

fn read(path: &Path, known: &HashMap<String, Known>, full: bool) -> Read {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Read::Vanished,
        Err(e) => return Read::Content { size: -1, mtime_ns: 0, content: Err(e.to_string()) },
    };
    let size = meta.len() as i64;
    let mtime_ns = meta.modified().map_or(0, unix_ns);
    let k = path.to_str().and_then(|p| known.get(p));
    if !full && k.is_some_and(|k| k.size == size && k.mtime_ns == mtime_ns && !k.missing) {
        return Read::Same;
    }
    let content = match path.to_str() {
        Some(_) => tags::read(path).map_err(|e| format!("{e:#}")),
        None => Err("the path is not UTF-8".into()),
    };
    Read::Content { size, mtime_ns, content }
}

impl Read {
    fn store(self, tx: &Transaction, path: &str, now: i64) -> Result<Outcome> {
        let (size, mtime_ns, content) = match self {
            Read::Vanished => {
                let n = tx.execute(
                    "UPDATE file SET missing_since = ?2 WHERE path = ?1 AND missing_since IS NULL",
                    params![path, now],
                )?;
                return Ok(if n > 0 { Outcome::Vanished } else { Outcome::Unchanged });
            }
            Read::Same => {
                tx.execute("UPDATE file SET last_seen = ?2 WHERE path = ?1", params![path, now])?;
                return Ok(Outcome::Unchanged);
            }
            Read::Content { size, mtime_ns, content } => (size, mtime_ns, content),
        };
        let before: Option<(i64, i64, bool)> = tx
            .query_row("SELECT size, mtime_ns, missing_since IS NOT NULL FROM file WHERE path = ?1", [path], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        let (duration, error, tags) = match content {
            Ok(c) => (Some(c.duration_ms), None, c.tags),
            Err(e) => (None, Some(e), vec![]),
        };
        let id: i64 = tx.query_row(
            "INSERT INTO file (path, size, mtime_ns, duration_ms, last_seen, error) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (path) DO UPDATE SET size = ?2, mtime_ns = ?3, duration_ms = ?4, last_seen = ?5,
               error = ?6, missing_since = NULL
             RETURNING id",
            params![path, size, mtime_ns, duration, now, error],
            |r| r.get(0),
        )?;
        tx.execute("DELETE FROM tag WHERE file = ?1", [id])?;
        let mut insert = tx.prepare_cached("INSERT INTO tag (file, pos, key, value) VALUES (?1, ?2, ?3, ?4)")?;
        for (i, (key, value)) in tags.iter().enumerate() {
            insert.execute(params![id, i as i64, key, value])?;
        }
        Ok(match before {
            None | Some((_, _, true)) => Outcome::Added,
            Some((s, m, _)) if (s, m) == (size, mtime_ns) => Outcome::Unchanged,
            Some(_) => Outcome::Changed,
        })
    }
}

pub(crate) fn unix_ns(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64)
}


#[cfg(test)]
mod tests {
    use super::*;

    /// A database of version 5 still held the decisions.
    #[test]
    fn decisions_of_version_5_move_to_the_file() {
        let dir = std::env::temp_dir().join(format!("koechel-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("collection.sqlite");
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE root (name TEXT PRIMARY KEY, path TEXT NOT NULL UNIQUE);
             CREATE TABLE park (path TEXT PRIMARY KEY, parked INTEGER NOT NULL, note TEXT, since INTEGER NOT NULL);
             CREATE TABLE file (id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE);
             INSERT INTO root VALUES ('music', '/m/Music');
             INSERT INTO park VALUES ('/m/Music/Kids', 1, 'never', 0), ('/m/Music/Kids/Good', 0, NULL, 0),
                                     ('/elsewhere', 1, NULL, 0);
             INSERT INTO file VALUES (1, '/m/Music/Kids/1.flac');
             PRAGMA user_version = 5;",
        )
        .unwrap();
        drop(conn);

        let c = Collection::open(&db).unwrap();
        assert_eq!(c.decisions.roots, [Root { name: "music".into(), path: "/m/Music".into() }]);
        assert_eq!(c.decisions.parks, [Park { path: "/m/Music/Kids".into(), note: Some("never".into()) }]);
        let files: i64 = c.conn.query_row("SELECT count(*) FROM file", [], |r| r.get(0)).unwrap();
        assert_eq!(files, 0, "rebuilt");
        assert!(dir.join("collection.sqlite.v5").exists());
        let text = std::fs::read_to_string(dir.join("collection.yaml")).unwrap();
        assert!(text.contains("path: music/Kids"), "{text}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
