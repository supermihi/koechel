//! An extract: a [`Subgraph`] of MusicBrainz written to files, the
//! [`Source`](crate::subgraph::Source) of the test instances, recorded from
//! the mirror only on purpose (D3, D6).
//!
//! Layout (one pretty-printed JSON file per entity, so diffs stay readable):
//!
//! ```text
//! <dir>/manifest.json            owned releases + mirror state
//! <dir>/release/<mbid>.json
//! <dir>/recording/<mbid>.json
//! <dir>/work/<mbid>.json
//! <dir>/artist/<mbid>.json
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::subgraph::{KINDS, OwnedRelease, Subgraph};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    /// The MBIDs of the owned releases whose subgraph it is.
    pub owned_releases: Vec<String>,
    /// `replication_control.current_replication_sequence` of the mirror it
    /// was recorded from.
    pub mb_replication_sequence: Option<i32>,
    /// Number of entity files per kind.
    pub counts: BTreeMap<String, usize>,
}

pub struct Extract {
    dir: PathBuf,
}

impl Extract {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Replace its content by `subgraph`, so that entities that dropped out
    /// do not linger.
    pub fn write(&self, subgraph: &Subgraph) -> Result<Manifest> {
        for kind in KINDS {
            let d = self.dir.join(kind);
            if d.exists() {
                fs::remove_dir_all(&d).with_context(|| format!("removing {}", d.display()))?;
            }
        }
        let mut counts = BTreeMap::new();
        for (kind, entities) in &subgraph.entities {
            let d = self.dir.join(kind);
            fs::create_dir_all(&d)?;
            for (mbid, v) in entities {
                write_json(&d.join(format!("{mbid}.json")), v)?;
            }
            counts.insert(kind.to_string(), entities.len());
        }
        let owned_releases = subgraph.releases().map(|(id, _)| id.clone()).collect();
        let manifest = Manifest { owned_releases, mb_replication_sequence: subgraph.mb_replication_sequence, counts };
        write_json(&self.dir.join("manifest.json"), &manifest)?;
        Ok(manifest)
    }

    /// The subgraph of `owned`, each of which it must have. Its releases are
    /// those of `owned` (media trims are the recorded ones), the other
    /// entities all it has.
    pub fn read(&self, owned: &[OwnedRelease]) -> Result<Subgraph> {
        let manifest = self.manifest()?;
        let mut entities = BTreeMap::new();
        for kind in KINDS {
            entities.insert(kind, self.entities(kind)?);
        }
        let releases = entities.get_mut("release").unwrap();
        if let Some(r) = owned.iter().find(|r| !releases.contains_key(&r.mbid)) {
            bail!("release {} is not in the extract {}", r.mbid, self.dir.display());
        }
        releases.retain(|id, _| owned.iter().any(|r| &r.mbid == id));
        Ok(Subgraph { entities, mb_replication_sequence: manifest.mb_replication_sequence })
    }

    pub fn manifest(&self) -> Result<Manifest> {
        let p = self.dir.join("manifest.json");
        let text = fs::read_to_string(&p).with_context(|| {
            format!(
                "reading {} (no extract yet? run `cargo testdata fetch`)",
                p.display()
            )
        })?;
        Ok(serde_json::from_str(&text)?)
    }

    /// All entities of a kind, keyed by MBID.
    pub fn entities(&self, kind: &str) -> Result<BTreeMap<String, Value>> {
        let mut out = BTreeMap::new();
        let d = self.dir.join(kind);
        if !d.exists() {
            return Ok(out);
        }
        for entry in fs::read_dir(&d)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "json") {
                let mbid = path.file_stem().unwrap().to_string_lossy().into_owned();
                let text = fs::read_to_string(&path)?;
                let value = serde_json::from_str(&text)
                    .with_context(|| format!("parsing {}", path.display()))?;
                out.insert(mbid, value);
            }
        }
        Ok(out)
    }
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}
