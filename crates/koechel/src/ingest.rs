//! The jobs of ingestion that a server runs in the background: updating the
//! files (a scan, then a match), and adding releases to the music database
//! (reading their subgraph from MusicBrainz and projecting it, D3, D38).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use koechel_api::{AddPhase, AddStatus, ProjectStatus, ReleaseState, UpdatePhase, UpdateStatus};

use crate::candidates::MatchRunner;
use crate::collection::Scanner;
use crate::collection_file::{self, Decisions};
use crate::project;
use crate::subgraph::{OwnedRelease, Source, Subgraph};

fn added(d: &Decisions) -> impl Iterator<Item = &str> {
    d.releases.iter().filter(|r| r.state == ReleaseState::Added).map(|r| r.mbid.as_str())
}

/// Added releases, and no MusicBrainz to read them from.
#[derive(Debug)]
pub struct NoMirror(usize);

impl std::fmt::Display for NoMirror {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} added releases: projecting them needs a MusicBrainz mirror", self.0)
    }
}

impl std::error::Error for NoMirror {}

/// The subgraph of the added releases of `d`, from `source`.
pub(crate) fn read(d: &Decisions, source: Option<&Source>) -> Result<Subgraph> {
    let owned: Vec<OwnedRelease> = added(d).map(OwnedRelease::whole).collect();
    match source {
        Some(s) => s.read(&owned),
        None if owned.is_empty() => Ok(Subgraph::default()),
        None => Err(NoMirror(owned.len()).into()),
    }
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
    source: Option<Source>,
    covers: Option<PathBuf>,
    /// The status, and whether to run once more.
    state: Arc<Mutex<(AddStatus, bool)>>,
    /// Held while projecting, also by the server's own projections.
    projecting: Arc<Mutex<()>>,
}

impl AddRunner {
    /// For the collection database `collection` and the music database `db`,
    /// reading MB from `source` and downloading cover images into `covers`.
    pub fn new(collection: &Path, db: &Path, source: Option<&Source>, covers: Option<&Path>, projecting: Arc<Mutex<()>>) -> Self {
        Self {
            collection: collection.to_path_buf(),
            db: db.to_path_buf(),
            source: source.cloned(),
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
            *s = AddStatus { running: true, phase: Some(AddPhase::Reading), ..AddStatus::default() };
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
                        *s = AddStatus { running: true, phase: Some(AddPhase::Reading), ..AddStatus::default() };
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
        let subgraph = read(&d, self.source.as_ref())?;
        // The check before adding does not cover a replication since.
        crate::sync::ensure_in_sync(&self.db, subgraph.mb_replication_sequence)?;
        let mut status = AddStatus::default();
        self.update(|(s, _)| s.phase = Some(AddPhase::Projecting));
        {
            let _projecting = self.projecting.lock().unwrap_or_else(|e| e.into_inner());
            status.projected = Some(replace(&subgraph, &d, &self.db)?);
        }
        // Searchable before the images, which the server delivers from the cache once there.
        if let Some(dir) = &self.covers {
            self.update(|(s, _)| (s.phase, s.projected) = (Some(AddPhase::Covers), status.projected.clone()));
            let c = crate::covers::download(&subgraph, dir, false)?;
            (status.covers_new, status.covers_failed) = (c.new as u64, c.failed as u64);
        }
        Ok(status)
    }
}

/// Replace `db` by the projection of `subgraph`, so that searches see it only
/// when it is complete.
pub(crate) fn replace(subgraph: &Subgraph, d: &Decisions, db: &Path) -> Result<ProjectStatus> {
    let tmp = db.with_extension("sqlite.tmp");
    let status = project_into(subgraph, d, &tmp)?;
    std::fs::rename(&tmp, db).with_context(|| format!("replacing {}", db.display()))?;
    Ok(status)
}

/// Write the projection of `subgraph` with the settings of `d` to `db`.
pub(crate) fn project_into(subgraph: &Subgraph, d: &Decisions, db: &Path) -> Result<ProjectStatus> {
    let stats = project::project(subgraph, &d.settings, db)?;
    Ok(ProjectStatus { releases: stats.owned_releases as u64, albums: stats.albums as u64, recordings: stats.recordings as u64 })
}
