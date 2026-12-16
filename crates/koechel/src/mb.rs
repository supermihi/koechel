//! Typed, read-only view of snapshot entities (the JSON written by `fetch`).
//! Only the fields projection uses; everything else stays in the snapshot.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use anyhow::{Context, Result};

/// MB's special-purpose artists, which never become credits.
pub const SPECIAL_ARTISTS: [&str; 2] = [
    "89ad4ac3-39f7-470e-963a-56509c546377", // Various Artists
    "125ec42a-7229-4250-afc5-e057484327fe", // [unknown]
];

pub fn parse<T: DeserializeOwned>(mbid: &str, v: Value) -> Result<T> {
    serde_json::from_value(v).with_context(|| format!("parsing snapshot entity {mbid}"))
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreditName {
    pub artist: String,
    pub name: String,
    #[serde(default)]
    pub join_phrase: String,
}

/// An artist credit rendered as MB prints it ("A, B & C").
pub fn credit_string(ac: &[CreditName]) -> String {
    ac.iter().map(|c| format!("{}{}", c.name, c.join_phrase)).collect()
}

#[derive(Debug, Clone, Deserialize)]
pub struct Attribute {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rel {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub direction: Option<String>,
    pub target_type: String,
    pub target: String,
    #[serde(default)]
    pub target_credit: Option<String>,
    #[serde(default)]
    pub attributes: Vec<Attribute>,
    #[serde(default)]
    pub begin: Option<String>,
}

impl Rel {
    pub fn has_attr(&self, name: &str) -> bool {
        self.attributes.iter().any(|a| a.name == name)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Alias {
    pub name: String,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub primary: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Artist {
    pub mbid: String,
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub aliases: Vec<Alias>,
    /// Only `member of band`, as a member (D32).
    #[serde(default)]
    pub relationships: Vec<Rel>,
}

impl Artist {
    /// The groups this artist is (or was) a member of.
    pub fn groups(&self) -> impl Iterator<Item = &str> {
        self.relationships
            .iter()
            .filter(|r| r.kind == "member of band" && r.direction.as_deref() == Some("forward"))
            .map(|r| r.target.as_str())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Work {
    pub mbid: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<Alias>,
    #[serde(default)]
    pub relationships: Vec<Rel>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MbRecording {
    pub mbid: String,
    pub name: String,
    #[serde(default)]
    pub length_ms: Option<i64>,
    #[serde(default)]
    pub artist_credit: Vec<CreditName>,
    #[serde(default)]
    pub relationships: Vec<Rel>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseGroup {
    pub mbid: String,
    pub name: String,
    #[serde(default)]
    pub first_release_date: Option<String>,
    #[serde(default)]
    pub artist_credit: Vec<CreditName>,
    /// The front cover MB shows for the release group, of any of its releases.
    #[serde(default)]
    pub cover: Option<Cover>,
}

/// A front image in the Cover Art Archive.
#[derive(Debug, Clone, Deserialize)]
pub struct Cover {
    /// MBID of the release it is of.
    pub release: String,
    pub id: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Event {
    #[serde(default)]
    pub date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MbTrack {
    pub mbid: String,
    pub position: i32,
    pub name: String,
    #[serde(default)]
    pub length_ms: Option<i64>,
    #[serde(default)]
    pub artist_credit: Vec<CreditName>,
    pub recording: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Medium {
    pub position: i32,
    #[serde(default)]
    pub tracks: Vec<MbTrack>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub mbid: String,
    pub name: String,
    #[serde(default)]
    pub artist_credit: Vec<CreditName>,
    pub release_group: ReleaseGroup,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub media: Vec<Medium>,
    /// Id of its front image in the Cover Art Archive.
    #[serde(default)]
    pub front_cover: Option<i64>,
}

impl Release {
    /// The date of its earliest release event.
    pub fn date(&self) -> Option<&str> {
        self.events.iter().filter_map(|e| e.date.as_deref()).min()
    }
}

/// The year of an MB partial date ("1982-12" → 1982).
pub fn year(date: &str) -> Option<i32> {
    date.get(..4)?.parse().ok()
}
