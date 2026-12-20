//! Blocking client for the HTTP API, for the CLI, the TUI and acceptance tests.

use std::fmt;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{
    AlbumDetail, ArtistDetail, CandidateDetail, CandidateList, AddRequest, AddStatus, CollectionRelease, Coverage, IdentifyRequest, ProjectOutcome, SyncStatus, UpdateStatus, ErrorBody, InventorySettings, InventorySettingsChange, MatchStatus, ParkChange, ParkMark, ParkRequest, Progress, RecordingDetail, Pill, Query, Results,
    ScanRequest, ScanStatus, Strength, Suggestion, UnparkRequest, WorkDetail,
};

#[derive(Debug)]
pub enum Error {
    /// No usable response: connection failure, undecodable body, …
    Transport(ureq::Error),
    /// The server answered with an error status.
    Api { status: u16, message: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Transport(e) => write!(f, "{e}"),
            Error::Api { status, message } => write!(f, "HTTP {status}: {message}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        Error::Transport(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Client {
    base_url: String,
    agent: ureq::Agent,
}

impl Client {
    /// `base_url` without the `/api` suffix, e.g. `http://127.0.0.1:7878`.
    pub fn new(base_url: impl Into<String>) -> Self {
        let agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        Self { base_url: base_url.into().trim_end_matches('/').to_string(), agent }
    }

    /// Suggestions completing the trailing words of `query.text`.
    pub fn suggest(&self, query: &Query) -> Result<Vec<Suggestion>> {
        self.post("suggest", query)
    }

    pub fn results(&self, query: &Query) -> Result<Results> {
        self.post("results", query)
    }

    pub fn recording(&self, id: &str) -> Result<RecordingDetail> {
        self.get(&format!("recordings/{id}"))
    }

    pub fn album(&self, id: &str) -> Result<AlbumDetail> {
        self.get(&format!("albums/{id}"))
    }

    pub fn artist(&self, id: &str) -> Result<ArtistDetail> {
        self.get(&format!("artists/{id}"))
    }

    pub fn work(&self, id: &str) -> Result<WorkDetail> {
        self.get(&format!("works/{id}"))
    }

    pub fn inventory_settings(&self) -> Result<InventorySettings> {
        self.get("inventory/settings")
    }

    /// Replace the inventory settings; returns them with resolved paths.
    /// Status 409 if a root to remove holds parks and `force` is not set.
    pub fn set_inventory_settings(&self, settings: &InventorySettingsChange) -> Result<InventorySettings> {
        read(self.agent.put(self.url("inventory/settings")).send_json(settings)?)
    }

    /// Start a scan; status 409 if one is running.
    pub fn start_scan(&self, request: &ScanRequest) -> Result<ScanStatus> {
        self.post("inventory/scan", request)
    }

    pub fn scan_status(&self) -> Result<ScanStatus> {
        self.get("inventory/scan")
    }

    /// Coverage of a directory of the inventory, or of all of it.
    pub fn coverage(&self, path: Option<&str>) -> Result<Coverage> {
        let mut req = self.agent.get(self.url("inventory/coverage"));
        if let Some(path) = path {
            req = req.query("path", path);
        }
        read(req.call()?)
    }

    /// Where a directory, or the whole inventory, stands in ingestion.
    pub fn progress(&self, path: Option<&str>) -> Result<Progress> {
        let mut req = self.agent.get(self.url("inventory/progress"));
        if let Some(path) = path {
            req = req.query("path", path);
        }
        read(req.call()?)
    }

    pub fn park(&self, request: &ParkRequest) -> Result<ParkChange> {
        self.post("inventory/park", request)
    }

    pub fn unpark(&self, request: &UnparkRequest) -> Result<ParkChange> {
        self.post("inventory/unpark", request)
    }

    /// All marks of parking and unparking.
    pub fn parked(&self) -> Result<Vec<ParkMark>> {
        self.get("inventory/parked")
    }

    /// Start updating the files: a scan, then a match; status 409 if one is running.
    pub fn start_update(&self, request: &ScanRequest) -> Result<UpdateStatus> {
        self.post("update", request)
    }

    pub fn update_status(&self) -> Result<UpdateStatus> {
        self.get("update")
    }

    /// Start a match; status 409 if one is running.
    pub fn start_match(&self) -> Result<MatchStatus> {
        read(self.agent.post(self.url("match")).send_empty()?)
    }

    pub fn match_status(&self) -> Result<MatchStatus> {
        self.get("match")
    }

    /// The candidates of these strengths (all if empty), of a directory or of all.
    pub fn candidates(&self, strengths: &[Strength], path: Option<&str>) -> Result<CandidateList> {
        self.candidates_page(strengths, path, None, 0)
    }

    /// At most `limit` of the candidates, from `offset` on.
    pub fn candidates_page(
        &self,
        strengths: &[Strength],
        path: Option<&str>,
        limit: Option<usize>,
        offset: usize,
    ) -> Result<CandidateList> {
        let mut req = self.agent.get(self.url("candidates"));
        if !strengths.is_empty() {
            req = req.query("strengths", strengths.iter().map(|s| s.name()).collect::<Vec<_>>().join(","));
        }
        if let Some(limit) = limit {
            req = req.query("limit", limit.to_string());
        }
        if offset > 0 {
            req = req.query("offset", offset.to_string());
        }
        if let Some(path) = path {
            req = req.query("path", path);
        }
        read(req.call()?)
    }

    pub fn candidate(&self, id: i64) -> Result<CandidateDetail> {
        self.get(&format!("candidates/{id}"))
    }

    /// Take a candidate's files as the release `release_id`, one of its editions.
    pub fn identify(&self, candidate: i64, release_id: &str) -> Result<CollectionRelease> {
        self.post(&format!("candidates/{candidate}/identify"), &IdentifyRequest { release_id: release_id.into() })
    }

    /// The releases of the collection.
    pub fn releases(&self) -> Result<Vec<CollectionRelease>> {
        self.get("releases")
    }

    /// Add releases of the collection to the music database.
    pub fn add(&self, release_ids: &[String]) -> Result<Vec<CollectionRelease>> {
        self.post("releases/add", &AddRequest { release_ids: release_ids.to_vec() })
    }

    pub fn add_status(&self) -> Result<AddStatus> {
        self.get("releases/add")
    }

    /// Rebuild the music database from the added releases and MusicBrainz.
    pub fn project(&self) -> Result<ProjectOutcome> {
        read(self.agent.post(self.url("project")).send_empty()?)
    }

    /// Whether MusicBrainz has changed since the music database was built.
    pub fn sync_status(&self) -> Result<SyncStatus> {
        self.get("sync")
    }

    /// Start a sync with MusicBrainz.
    pub fn sync(&self) -> Result<SyncStatus> {
        read(self.agent.post(self.url("sync")).send_empty()?)
    }

    /// Put the pending sync in use.
    pub fn accept_sync(&self) -> Result<SyncStatus> {
        read(self.agent.post(self.url("sync/accept")).send_empty()?)
    }

    /// Display name of a pill's entity; `None` if there is no such entity.
    pub fn pill_name(&self, pill: &Pill) -> Result<Option<String>> {
        let name = match pill {
            Pill::Artist(id) => self.artist(id).map(|a| a.name),
            Pill::Work(id) => self.work(id).map(|w| w.name),
            Pill::Album(id) => self.album(id).map(|a| a.summary.title),
        };
        match name {
            Ok(name) => Ok(Some(name)),
            Err(Error::Api { status: 404, .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn post<B: Serialize, T: DeserializeOwned>(&self, path: &str, body: &B) -> Result<T> {
        read(self.agent.post(self.url(path)).send_json(body)?)
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        read(self.agent.get(self.url(path)).call()?)
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/{path}", self.base_url)
    }
}

fn read<T: DeserializeOwned>(mut resp: ureq::http::Response<ureq::Body>) -> Result<T> {
    let status = resp.status().as_u16();
    if status >= 400 {
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        let message = serde_json::from_str::<ErrorBody>(&text).map_or(text, |e| e.error);
        return Err(Error::Api { status, message });
    }
    Ok(resp.body_mut().read_json()?)
}
