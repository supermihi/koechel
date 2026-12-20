//! Test instances: the source of owned releases and settings for test data.
//! An instance is a directory `testdata/<name>/` with
//!
//! - `instance.yaml`: the user truth (owned releases) + projection settings
//! - `extract/`: its MB subgraph (committed, re-fetched from the mirror by
//!   `fetch` only on purpose; D3)
//!
//! The database built from it lives in `target/instances/<name>/kv.sqlite`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use koechel::extract::{Extract, Manifest};
use koechel::project::{self, Settings};
use koechel::subgraph::OwnedRelease;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct InstanceFile {
    pub releases: Vec<ReleaseEntry>,
    #[serde(default)]
    pub settings: Settings,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseEntry {
    pub mbid: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub why: Option<String>,
    /// Test-data trim: only these discs are written to the extract; the
    /// release is still owned as a whole (decisions D38).
    #[serde(default)]
    pub media: Option<Vec<i32>>,
}

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

pub struct Instance {
    pub name: String,
    pub dir: PathBuf,
}

impl Instance {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_string(), dir: workspace_root().join("testdata").join(name) }
    }

    pub fn file(&self) -> Result<InstanceFile> {
        let p = self.dir.join("instance.yaml");
        let text = fs::read_to_string(&p).with_context(|| format!("reading {}", p.display()))?;
        serde_yaml::from_str(&text).with_context(|| format!("parsing {}", p.display()))
    }

    pub fn extract(&self) -> Extract {
        Extract::new(self.dir.join("extract"))
    }

    /// The owned releases of `instance.yaml`.
    pub fn owned(&self) -> Result<Vec<OwnedRelease>> {
        Ok(self.file()?.releases.iter().map(|e| OwnedRelease { mbid: e.mbid.clone(), media: e.media.clone() }).collect())
    }

    pub fn default_db(&self) -> PathBuf {
        workspace_root().join("target/instances").join(&self.name).join("kv.sqlite")
    }

    /// Fetch the extract of the instance's owned releases from the mirror.
    pub fn fetch(&self, database_url: &str) -> Result<Manifest> {
        self.extract().write(&koechel::mirror::read(database_url, &self.owned()?)?)
    }

    /// Rebuild the database from scratch from the committed extract.
    pub fn rebuild(&self, db: &Path) -> Result<project::Stats> {
        let subgraph = self.extract().read(&self.owned()?)?;
        project::project(&subgraph, &self.file()?.settings, db)
    }
}
