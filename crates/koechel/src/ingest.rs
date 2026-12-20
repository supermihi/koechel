//! The two ingestion stages (D3) for a collection: fetch its approved
//! releases from MB into the snapshot next to `collection.yaml` (D38), and
//! project the snapshot into the music database.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use koechel_api::{FetchStatus, ProjectStatus, ReleaseState};

use crate::collection_file::{self, Decisions};
use crate::fetch::OwnedRelease;
use crate::project;
use crate::snapshot::Snapshot;

/// The snapshot of the collection whose database is `collection`.
pub fn snapshot(collection: &Path) -> Snapshot {
    Snapshot::new(collection.with_file_name("snapshot"))
}

fn approved(d: &Decisions) -> impl Iterator<Item = &str> {
    d.releases.iter().filter(|r| r.state == ReleaseState::Approved).map(|r| r.mbid.as_str())
}

/// The fetch of a server process: at most one at a time.
#[derive(Clone)]
pub struct FetchRunner {
    collection: PathBuf,
    mirror: String,
    covers: Option<PathBuf>,
    status: Arc<Mutex<FetchStatus>>,
}

impl FetchRunner {
    /// For the collection database `collection`, from the MB mirror at the
    /// URL `mirror`, downloading cover images into `covers`.
    pub fn new(collection: &Path, mirror: &str, covers: Option<&Path>) -> Self {
        Self {
            collection: collection.to_path_buf(),
            mirror: mirror.to_string(),
            covers: covers.map(Path::to_path_buf),
            status: Arc::default(),
        }
    }

    fn update<T>(&self, f: impl FnOnce(&mut FetchStatus) -> T) -> T {
        f(&mut self.status.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn status(&self) -> FetchStatus {
        self.update(|s| s.clone())
    }

    /// Start a fetch on a background thread; false if one is running.
    pub fn start(&self) -> bool {
        let free = self.update(|s| {
            let free = !s.running;
            if free {
                *s = FetchStatus { running: true, ..FetchStatus::default() };
            }
            free
        });
        if free {
            let me = self.clone();
            std::thread::spawn(move || {
                let result = std::panic::catch_unwind(|| me.run()).unwrap_or_else(|_| bail!("the fetch crashed"));
                me.update(|s| match result {
                    Ok(done) => *s = done,
                    Err(e) => *s = FetchStatus { failure: Some(format!("{e:#}")), ..FetchStatus::default() },
                });
            });
        }
        free
    }

    fn run(&self) -> Result<FetchStatus> {
        let d = collection_file::load(&collection_file::path(&self.collection))?;
        let owned: Vec<OwnedRelease> = approved(&d).map(|mbid| OwnedRelease { mbid: mbid.into(), media: None }).collect();
        let mut client = crate::fetch::connect(&self.mirror)?;
        let snapshot = snapshot(&self.collection);
        let m = crate::fetch::fetch(&mut client, &owned, &snapshot)?;
        let mut status = FetchStatus {
            running: false,
            failure: None,
            releases: m.owned_releases.len() as u64,
            entities: m.counts.values().sum::<usize>() as u64,
            ..FetchStatus::default()
        };
        if let Some(dir) = &self.covers {
            let c = crate::covers::download(&snapshot, dir, false)?;
            (status.covers_new, status.covers_present, status.covers_failed) =
                (c.new as u64, c.present as u64, c.failed as u64);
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
        unfetched: approved(&d).filter(|m| !fetched.iter().any(|f| f == m)).count() as u64,
    }))
}
