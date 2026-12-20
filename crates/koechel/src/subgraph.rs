//! What projection reads of MusicBrainz: the subgraph of the owned releases,
//! entities as MB's web service renders them, from a [`Source`] (D3).

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::Result;
use serde_json::Value;

/// The entity kinds, as named in MB.
pub const KINDS: [&str; 4] = ["release", "recording", "work", "artist"];

/// Entities by kind, then MBID.
pub type Entities = BTreeMap<&'static str, BTreeMap<String, Value>>;

/// An owned release to read.
#[derive(Debug, Clone)]
pub struct OwnedRelease {
    pub mbid: String,
    /// Test-data trim: only these media (by position). The release is still
    /// owned as a whole; the other media are simply absent.
    pub media: Option<Vec<i32>>,
}

impl OwnedRelease {
    pub fn whole(mbid: &str) -> Self {
        Self { mbid: mbid.to_string(), media: None }
    }
}

/// The subgraph of some owned releases, in one state of MB.
#[derive(Debug, Default)]
pub struct Subgraph {
    /// Its releases are exactly the owned ones.
    pub entities: Entities,
    /// `replication_control.current_replication_sequence` of the mirror it
    /// was read from.
    pub mb_replication_sequence: Option<i32>,
}

impl Subgraph {
    pub fn releases(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.entities.get("release").into_iter().flatten()
    }
}

/// Where projection reads MB from.
#[derive(Debug, Clone)]
pub enum Source {
    /// URL of the mirror's database.
    Mirror(String),
    /// Directory of an [`Extract`](crate::extract::Extract), for tests.
    Extract(PathBuf),
}

impl Source {
    /// The subgraph of `owned`; an empty one without reading anything if
    /// there are none.
    pub fn read(&self, owned: &[OwnedRelease]) -> Result<Subgraph> {
        if owned.is_empty() {
            return Ok(Subgraph::default());
        }
        match self {
            Source::Mirror(url) => crate::mirror::read(url, owned),
            Source::Extract(dir) => crate::extract::Extract::new(dir.clone()).read(owned),
        }
    }

    /// The replication sequence that [`read`](Self::read) reads now: the
    /// mirror's current one, an extract's recorded one.
    pub fn current_sequence(&self) -> Result<Option<i32>> {
        match self {
            Source::Mirror(url) => crate::mirror::current_sequence(url),
            Source::Extract(dir) => Ok(crate::extract::Extract::new(dir.clone()).manifest()?.mb_replication_sequence),
        }
    }
}
