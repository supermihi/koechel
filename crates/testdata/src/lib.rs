//! Test instances: homes whose collection is written by hand and whose MB
//! extract is committed. An instance is a directory `testdata/<name>/` with
//!
//! - `collection.yaml` and `settings.yaml`: as in a home, the owned releases
//!   added without files
//! - `extract/`: their MB subgraph (committed, re-fetched from the mirror by
//!   `fetch` only on purpose; D3)
//!
//! Its home is built in `target/instances/<name>/`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use koechel::collection_file::{self, Decisions};
use koechel::extract::{Extract, Manifest};
use koechel::ingest;
use koechel::subgraph::{Source, Subgraph};
use koechel_api::ProjectStatus;

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// The files of a home that an instance holds.
const HOME_FILES: [&str; 2] = ["collection.yaml", "settings.yaml"];

pub struct Instance {
    pub name: String,
    pub dir: PathBuf,
}

impl Instance {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_string(), dir: workspace_root().join("testdata").join(name) }
    }

    /// The decisions of the instance's `collection.yaml` and `settings.yaml`.
    pub fn decisions(&self) -> Result<Decisions> {
        collection_file::load(&self.dir.join("collection.yaml"))
    }

    pub fn extract(&self) -> Extract {
        Extract::new(self.dir.join("extract"))
    }

    /// The subgraph of the instance's releases, from its extract.
    pub fn subgraph(&self) -> Result<Subgraph> {
        ingest::read(&self.decisions()?, Some(&Source::Extract(self.extract().dir().to_path_buf())))
    }

    pub fn default_db(&self) -> PathBuf {
        workspace_root().join("target/instances").join(&self.name).join("kv.sqlite")
    }

    /// Fetch the extract of the instance's releases from the mirror.
    pub fn fetch(&self, database_url: &str) -> Result<Manifest> {
        self.extract().write(&ingest::read(&self.decisions()?, Some(&Source::Mirror(database_url.to_string())))?)
    }

    /// Make the directory of `db` the instance's home: copy its collection
    /// and settings there and project the extract into `db`, from scratch.
    pub fn rebuild(&self, db: &Path) -> Result<ProjectStatus> {
        let home = db.parent().context("the database has no directory")?;
        fs::create_dir_all(home).with_context(|| format!("creating {}", home.display()))?;
        for f in HOME_FILES {
            fs::copy(self.dir.join(f), home.join(f)).with_context(|| format!("copying {f} of {}", self.name))?;
        }
        let d = collection_file::load(&home.join("collection.yaml"))?;
        ingest::replace(&self.subgraph()?, &d, db)
    }
}
