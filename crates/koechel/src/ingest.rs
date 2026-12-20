//! The jobs of ingestion that a server runs in the background: updating the
//! files (a scan, then a match), and adding releases to the music database
//! (fetching what the snapshot next to `collection.yaml` lacks, D3, D38, then
//! projecting it).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use koechel_api::{AddPhase, AddStatus, ProjectStatus, ReleaseState, UpdatePhase, UpdateStatus};

use crate::candidates::MatchRunner;
use crate::collection::Scanner;
use crate::collection_file::{self, Decisions};
use crate::project;
use crate::snapshot::Snapshot;

/// The snapshot of the collection whose database is `collection`.
pub fn snapshot(collection: &Path) -> Snapshot {
    Snapshot::new(collection.with_file_name("snapshot"))
}

fn added(d: &Decisions) -> impl Iterator<Item = &str> {
    d.releases.iter().filter(|r| r.state == ReleaseState::Added).map(|r| r.mbid.as_str())
}

/// The releases in the music database `db`; none if there is none.
pub fn searchable(db: &Path) -> HashSet<String> {
    let read = || -> Result<HashSet<String>> {
        let conn = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut stmt = conn.prepare("SELECT id FROM release")?;
        let ids = stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    };
    if db.exists() { read().unwrap_or_default() } else { HashSet::new() }
}

// Update ----------------------------------------------------------------------

/// The update of the files of a server process: a scan, then a match if the
/// server can match and the scan succeeded. At most one at a time.
#[derive(Clone)]
pub struct UpdateRunner {
    scanner: Scanner,
    matcher: Option<MatchRunner>,
    /// Running, and in which phase.
    state: Arc<Mutex<(bool, Option<UpdatePhase>)>>,
}

impl UpdateRunner {
    pub fn new(scanner: Scanner, matcher: Option<MatchRunner>) -> Self {
        Self { scanner, matcher, state: Arc::default() }
    }

    fn set(&self, running: bool, phase: Option<UpdatePhase>) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = (running, phase);
    }

    /// Start an update on a background thread; false if one, or a scan, is running.
    pub fn start(&self, full: bool) -> bool {
        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.0 || !self.scanner.claim() {
                return false;
            }
            *state = (true, Some(UpdatePhase::Scanning));
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let scanned = me.scanner.run_claimed(full);
            if let Some(m) = me.matcher.as_ref().filter(|m| scanned && m.claim()) {
                me.set(true, Some(UpdatePhase::Matching));
                m.run_claimed();
            }
            me.set(false, None);
        });
        true
    }

    pub fn status(&self) -> Result<UpdateStatus> {
        let (running, phase) = *self.state.lock().unwrap_or_else(|e| e.into_inner());
        Ok(UpdateStatus {
            running,
            phase,
            scan: self.scanner.status()?,
            matching: self.matcher.as_ref().map(MatchRunner::status),
            can_match: self.matcher.is_some(),
        })
    }
}

// Add -------------------------------------------------------------------------

/// Adding releases to the music database, for a server process: one job at
/// a time; adding while it runs makes it run once more.
#[derive(Clone)]
pub struct AddRunner {
    collection: PathBuf,
    db: PathBuf,
    mirror: Option<String>,
    covers: Option<PathBuf>,
    /// The status, and whether to run once more.
    state: Arc<Mutex<(AddStatus, bool)>>,
    /// Held while projecting, also by the server's own projections.
    projecting: Arc<Mutex<()>>,
}

impl AddRunner {
    /// For the collection database `collection` and the music database `db`,
    /// fetching from the MB mirror at the URL `mirror` and downloading cover
    /// images into `covers`.
    pub fn new(collection: &Path, db: &Path, mirror: Option<&str>, covers: Option<&Path>, projecting: Arc<Mutex<()>>) -> Self {
        Self {
            collection: collection.to_path_buf(),
            db: db.to_path_buf(),
            mirror: mirror.map(str::to_string),
            covers: covers.map(Path::to_path_buf),
            state: Arc::default(),
            projecting,
        }
    }

    fn update<T>(&self, f: impl FnOnce(&mut (AddStatus, bool)) -> T) -> T {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn status(&self) -> AddStatus {
        self.update(|s| s.0.clone())
    }

    /// Take the added releases into the music database on a background
    /// thread, or once more after the running job.
    pub fn start(&self) {
        let start = self.update(|(s, again)| {
            if s.running {
                *again = true;
                return false;
            }
            *s = AddStatus { running: true, phase: Some(AddPhase::Fetching), ..AddStatus::default() };
            true
        });
        if !start {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            loop {
                let result = std::panic::catch_unwind(|| me.run()).unwrap_or_else(|_| bail!("adding crashed"));
                let more = me.update(|(s, again)| {
                    match result {
                        Ok(done) => *s = done,
                        Err(e) => *s = AddStatus { failure: Some(format!("{e:#}")), ..AddStatus::default() },
                    }
                    if std::mem::take(again) {
                        *s = AddStatus { running: true, phase: Some(AddPhase::Fetching), ..AddStatus::default() };
                        return true;
                    }
                    false
                });
                if !more {
                    break;
                }
            }
        });
    }

    fn run(&self) -> Result<AddStatus> {
        let d = collection_file::load(&collection_file::path(&self.collection))?;
        let owned: Vec<String> = added(&d).map(str::to_string).collect();
        let snapshot = snapshot(&self.collection);
        let mut client = self.mirror.as_deref().map(crate::fetch::connect).transpose()?;
        let (_, fetched) = crate::fetch::fetch_missing(client.as_mut(), &owned, &snapshot)?;
        let mut status = AddStatus { fetched: fetched as u64, ..AddStatus::default() };
        self.update(|(s, _)| s.phase = Some(AddPhase::Projecting));
        {
            let _projecting = self.projecting.lock().unwrap_or_else(|e| e.into_inner());
            status.projected = project(&self.collection, &self.db)?;
        }
        // Searchable before the images, which the server delivers from the cache once there.
        if let Some(dir) = self.covers.as_ref().filter(|_| fetched > 0) {
            self.update(|(s, _)| (s.phase, s.fetched, s.projected) = (Some(AddPhase::Covers), status.fetched, status.projected.clone()));
            let c = crate::covers::download(&snapshot, dir, false)?;
            (status.covers_new, status.covers_failed) = (c.new as u64, c.failed as u64);
        }
        Ok(status)
    }
}

/// Replace the music database `db` by the projection of the snapshot of the
/// collection database `collection`, with the settings of `collection.yaml`.
/// `None` if nothing is fetched yet.
pub fn project(collection: &Path, db: &Path) -> Result<Option<ProjectStatus>> {
    let snapshot = snapshot(collection);
    if !snapshot.dir().join("manifest.json").exists() {
        return Ok(None);
    }
    let d = collection_file::load(&collection_file::path(collection))?;
    let tmp = db.with_extension("sqlite.tmp");
    let stats = project::project(&snapshot, &d.settings, &tmp)?;
    std::fs::rename(&tmp, db).with_context(|| format!("replacing {}", db.display()))?;
    let fetched = snapshot.manifest()?.owned_releases;
    Ok(Some(ProjectStatus {
        releases: stats.owned_releases as u64,
        albums: stats.albums as u64,
        recordings: stats.recordings as u64,
        unfetched: added(&d).filter(|m| !fetched.iter().any(|f| f == m)).count() as u64,
    }))
}
