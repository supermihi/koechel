//! Keeping the music database in sync with MusicBrainz on purpose (D3): it
//! is *behind* when MusicBrainz has changed since it was built; a *sync*
//! projects into a temporary database, compares it with the one in use, and
//! puts it in use at once if the collection is unchanged, else once accepted.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use koechel_api::{PendingSync, ProjectOutcome, ProjectStatus, SyncStatus, TableChanges};
use rusqlite::{Connection, OpenFlags, OptionalExtension};

use crate::collection_file::{self, Decisions};
use crate::ingest;
use crate::subgraph::{Source, Subgraph};

/// A request that contradicts the state of the sync.
#[derive(Debug)]
pub struct Conflict(pub String);

impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Conflict {}

fn behind_error() -> anyhow::Error {
    Conflict("MusicBrainz has changed since the music database was built: sync first".into()).into()
}

/// What the music database `db` was built from: the replication sequence,
/// and whether it has releases at all.
#[derive(Debug, Clone, Copy, Default)]
pub struct Built {
    pub sequence: Option<i32>,
    pub releases: bool,
}

impl Built {
    pub fn of(db: &Path) -> Result<Self> {
        if !db.exists() {
            return Ok(Self::default());
        }
        let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let seq: Option<String> =
            conn.query_row("SELECT value FROM meta WHERE key = 'mb_replication_sequence'", [], |r| r.get(0)).optional()?;
        let sequence = match seq {
            Some(s) => serde_json::from_str::<Option<i32>>(&s)?,
            None => None,
        };
        let releases = conn.query_row("SELECT EXISTS (SELECT 1 FROM release)", [], |r| r.get(0))?;
        Ok(Self { sequence, releases })
    }

    /// Whether MusicBrainz at `sequence` has changed since. A database
    /// without releases holds nothing of MusicBrainz, so it is never behind;
    /// nor is it if `sequence` is unknown.
    pub fn behind(&self, sequence: Option<i32>) -> bool {
        self.releases && sequence.is_some() && self.sequence != sequence
    }
}

/// Fails with a [`Conflict`] if `db` is behind MusicBrainz at `sequence`.
pub fn ensure_in_sync(db: &Path, sequence: Option<i32>) -> Result<()> {
    match Built::of(db)?.behind(sequence) {
        true => Err(behind_error()),
        false => Ok(()),
    }
}

// Comparing -------------------------------------------------------------------

/// Tables left out of the comparison: `meta` records how the database was
/// built, the others are derived from the compared ones (and so are virtual
/// tables, e.g. full-text indexes).
const SKIPPED: [&str; 3] = ["meta", "work_closure", "path"];

/// Tables whose rowid order is data (credits are in display order, D32), with
/// the columns within which it counts.
const ORDERED: [(&str, &str); 1] = [("credit", "subject_kind, subject_id")];

/// How the music database `new` differs from `old`: the tables that differ.
pub fn compare(old: &Path, new: &Path) -> Result<Vec<TableChanges>> {
    let conn = Connection::open_with_flags(old, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.execute("ATTACH DATABASE ?1 AS new", [new.to_string_lossy()])?;
    let tables = |schema: &str| -> Result<Vec<String>> {
        let sql = format!(
            "SELECT name FROM {schema}.sqlite_master m WHERE type = 'table'
               AND NOT EXISTS (SELECT 1 FROM {schema}.sqlite_master v
                               WHERE v.type = 'table' AND v.sql LIKE 'CREATE VIRTUAL%'
                                 AND (m.name = v.name OR m.name LIKE v.name || '\\_%' ESCAPE '\\'))"
        );
        let mut stmt = conn.prepare(&sql)?;
        let names = stmt.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(names.into_iter().filter(|n| !SKIPPED.contains(&n.as_str())).collect())
    };
    let mut names = tables("main")?;
    names.extend(tables("new")?);
    names.sort();
    names.dedup();
    let mut out = vec![];
    for table in names {
        let c = compare_table(&conn, &table)?;
        if c.added + c.removed + c.changed > 0 {
            out.push(c);
        }
    }
    Ok(out)
}

fn compare_table(conn: &Connection, table: &str) -> Result<TableChanges> {
    let columns = |schema: &str| -> Result<Vec<(String, i64)>> {
        let mut stmt = conn.prepare(&format!("SELECT name, pk FROM pragma_table_info(?1, '{schema}') ORDER BY cid"))?;
        let cols = stmt.query_map([table], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(cols)
    };
    let (old, new) = (columns("main")?, columns("new")?);
    let count = |schema: &str| -> Result<u64> {
        Ok(conn.query_row(&format!("SELECT count(*) FROM {schema}.{table}"), [], |r| r.get(0))?)
    };
    let mut changes = TableChanges { table: table.to_string(), ..Default::default() };
    if old != new {
        // Not comparable row by row (missing in one, or another schema).
        changes.added = if new.is_empty() { 0 } else { count("new")? };
        changes.removed = if old.is_empty() { 0 } else { count("main")? };
        return Ok(changes);
    }
    let mut pk: Vec<&(String, i64)> = old.iter().filter(|(_, pk)| *pk > 0).collect();
    pk.sort_by_key(|(_, n)| *n);
    let key = match pk.is_empty() {
        true => "*".to_string(),
        false => pk.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>().join(", "),
    };
    let rows = |schema: &str| match ORDERED.iter().find(|(t, _)| *t == table) {
        Some((_, within)) => {
            format!("SELECT *, row_number() OVER (PARTITION BY {within} ORDER BY rowid) AS rank_ FROM {schema}.{table}")
        }
        None => format!("SELECT * FROM {schema}.{table}"),
    };
    let sql = format!(
        "WITH o AS ({}), n AS ({})
         SELECT (SELECT count(*) FROM (SELECT {key} FROM n EXCEPT SELECT {key} FROM o)),
                (SELECT count(*) FROM (SELECT {key} FROM o EXCEPT SELECT {key} FROM n)),
                (SELECT count(*) FROM (SELECT {key} FROM (SELECT * FROM n EXCEPT SELECT * FROM o)
                                       INTERSECT SELECT {key} FROM o))",
        rows("main"),
        rows("new"),
    );
    (changes.added, changes.removed, changes.changed) =
        conn.query_row(&sql, [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).with_context(|| format!("comparing {table}"))?;
    Ok(changes)
}

// Syncing ---------------------------------------------------------------------

#[derive(Default)]
struct State {
    running: bool,
    failure: Option<String>,
    pending: Option<PendingSync>,
}

/// The sync of a server process's music database: one at a time, in the
/// background or as a projection. Its pending database is next to the
/// music database, so that it outlives the process.
#[derive(Clone)]
pub struct SyncRunner {
    collection: PathBuf,
    db: PathBuf,
    source: Option<Source>,
    state: Arc<Mutex<State>>,
    /// Held while projecting or replacing the music database.
    projecting: Arc<Mutex<()>>,
}

impl SyncRunner {
    /// With the pending sync of an earlier process, if any.
    pub fn new(collection: &Path, db: &Path, source: Option<&Source>, projecting: Arc<Mutex<()>>) -> Self {
        let me = Self {
            collection: collection.to_path_buf(),
            db: db.to_path_buf(),
            source: source.cloned(),
            state: Arc::default(),
            projecting,
        };
        match me.pending_on_disk() {
            Ok(pending) => me.state(|s| s.pending = pending),
            Err(e) => me.state(|s| s.failure = Some(format!("reading the pending sync: {e:#}"))),
        }
        me
    }

    fn pending_on_disk(&self) -> Result<Option<PendingSync>> {
        let path = self.pending_path();
        if !path.exists() {
            return Ok(None);
        }
        let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let count = |t: &str| conn.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get::<_, u64>(0));
        let projected = ProjectStatus { releases: count("release")?, albums: count("album")?, recordings: count("recording")? };
        let changes = compare(&self.db, &path)?;
        let (from, to) = (Built::of(&self.db)?.sequence, Built::of(&path)?.sequence);
        Ok(Some(PendingSync { from, to, projected, changes }))
    }

    fn state<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn pending_path(&self) -> PathBuf {
        self.db.with_extension("sqlite.sync")
    }

    pub fn status(&self) -> Result<SyncStatus> {
        let built = Built::of(&self.db)?;
        let mirror = match &self.source {
            Some(s) => s.current_sequence()?,
            None => None,
        };
        let (running, failure, pending) = self.state(|s| (s.running, s.failure.clone(), s.pending.clone()));
        Ok(SyncStatus { home: built.sequence, mirror, behind: built.behind(mirror), running, failure, pending })
    }

    /// Fails with a [`Conflict`] unless releases can be added now: no sync
    /// runs or is pending, and the music database is not behind.
    pub fn ensure_can_add(&self) -> Result<()> {
        let (running, pending) = self.state(|s| (s.running, s.pending.is_some()));
        if running {
            bail!(Conflict("a sync is running".into()));
        }
        if pending {
            bail!(Conflict("a sync that changes the collection is pending: accept it first".into()));
        }
        let mirror = match &self.source {
            Some(s) => s.current_sequence()?,
            None => None,
        };
        ensure_in_sync(&self.db, mirror)
    }

    /// Claim the sync for a run; false if one runs. Drops the pending one,
    /// whose database the run replaces.
    fn claim(&self) -> bool {
        self.state(|s| {
            if s.running {
                return false;
            }
            *s = State { running: true, ..State::default() };
            let _ = std::fs::remove_file(self.pending_path());
            true
        })
    }

    fn finish(&self, result: &Result<ProjectOutcome>) {
        self.state(|s| {
            s.running = false;
            match result {
                Ok(o) => s.pending = o.pending.clone(),
                Err(e) => s.failure = Some(format!("{e:#}")),
            }
        });
    }

    /// Start a sync on a background thread; false if one runs.
    pub fn start(&self) -> bool {
        if !self.claim() {
            return false;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| me.run(true)).unwrap_or_else(|_| bail!("the sync crashed"));
            me.finish(&result);
        });
        true
    }

    /// Rebuild the music database: a sync if MusicBrainz has changed since it
    /// was built, else it replaces it.
    pub fn project(&self) -> Result<ProjectOutcome> {
        if !self.claim() {
            bail!(Conflict("a sync is running".into()));
        }
        let result = self.run(false);
        self.finish(&result);
        result
    }

    /// Read the added releases and project them; a sync if `sync` or the
    /// music database is behind what was read.
    fn run(&self, sync: bool) -> Result<ProjectOutcome> {
        let d = collection_file::load(&collection_file::path(&self.collection))?;
        let subgraph = ingest::read(&d, self.source.as_ref())?;
        let built = Built::of(&self.db)?;
        if sync || built.behind(subgraph.mb_replication_sequence) {
            return self.sync(&subgraph, &d, built);
        }
        let _projecting = self.projecting.lock().unwrap_or_else(|e| e.into_inner());
        Ok(ProjectOutcome { projected: ingest::replace(&subgraph, &d, &self.db)?, pending: None })
    }

    fn sync(&self, subgraph: &Subgraph, d: &Decisions, built: Built) -> Result<ProjectOutcome> {
        let tmp = self.db.with_extension("sqlite.sync.tmp");
        let _projecting = self.projecting.lock().unwrap_or_else(|e| e.into_inner());
        let projected = ingest::project_into(subgraph, d, &tmp)?;
        let changes = compare(&self.db, &tmp)?;
        if changes.is_empty() {
            rename(&tmp, &self.db)?;
            return Ok(ProjectOutcome { projected, pending: None });
        }
        // Complete before it is pending: a pending database outlives the process.
        rename(&tmp, &self.pending_path())?;
        let pending = PendingSync { from: built.sequence, to: subgraph.mb_replication_sequence, projected: projected.clone(), changes };
        Ok(ProjectOutcome { projected, pending: Some(pending) })
    }

    /// Put the pending sync in use; what it built, or `None` if none is pending.
    pub fn accept(&self) -> Result<Option<ProjectStatus>> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.running {
            bail!(Conflict("a sync is running".into()));
        }
        let Some(pending) = &state.pending else { return Ok(None) };
        let projected = pending.projected.clone();
        {
            let _projecting = self.projecting.lock().unwrap_or_else(|e| e.into_inner());
            rename(&self.pending_path(), &self.db)?;
        }
        state.pending = None;
        Ok(Some(projected))
    }
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    std::fs::rename(from, to).with_context(|| format!("replacing {} by {}", to.display(), from.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(dir: &Path, name: &str, sql: &str) -> PathBuf {
        let p = dir.join(name);
        let _ = std::fs::remove_file(&p);
        let conn = Connection::open(&p).unwrap();
        conn.execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE artist (id TEXT PRIMARY KEY, display_name TEXT NOT NULL);
             CREATE TABLE credit (subject_kind TEXT, subject_id TEXT, artist TEXT);
             CREATE VIRTUAL TABLE name_fts USING fts5(norm);",
        )
        .unwrap();
        conn.execute_batch(sql).unwrap();
        p
    }

    #[test]
    fn compare_counts_rows_by_key_and_credits_by_order() {
        let dir = std::env::temp_dir().join(format!("koechel-sync-compare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = db(
            &dir,
            "old.sqlite",
            "INSERT INTO meta VALUES ('mb_replication_sequence', '1');
             INSERT INTO artist VALUES ('a', 'A'), ('b', 'B'), ('c', 'C');
             INSERT INTO credit VALUES ('recording', 'r', 'a'), ('recording', 'r', 'b');
             INSERT INTO name_fts VALUES ('a');",
        );
        let same = db(
            &dir,
            "same.sqlite",
            "INSERT INTO meta VALUES ('mb_replication_sequence', '2');
             INSERT INTO artist VALUES ('c', 'C'), ('b', 'B'), ('a', 'A');
             INSERT INTO credit VALUES ('recording', 'r', 'a'), ('recording', 'r', 'b');",
        );
        assert_eq!(compare(&old, &same).unwrap(), vec![]);
        let new = db(
            &dir,
            "new.sqlite",
            "INSERT INTO artist VALUES ('a', 'A'), ('b', 'Bee'), ('d', 'D');
             INSERT INTO credit VALUES ('recording', 'r', 'b'), ('recording', 'r', 'a');",
        );
        let t = |table: &str, added, removed, changed| TableChanges { table: table.into(), added, removed, changed };
        assert_eq!(compare(&old, &new).unwrap(), vec![t("artist", 1, 1, 1), t("credit", 2, 2, 0)]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
