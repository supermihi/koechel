//! `kv serve`: the stateless HTTP API over the query engine (decisions D27),
//! the only way into the engine for every client (D27). The OpenAPI spec
//! is generated from the handlers' `#[utoipa::path]` attributes and the
//! wire types of `koechel-api`; router and spec come from the same
//! `routes!` calls, so they cannot diverge.
//!
//! Each request opens its own `Engine` (read-only) or `Collection` on a
//! blocking thread: opening SQLite is cheap. Only the inventory and match
//! endpoints write, and only to the collection database (D38).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Json, Path as UrlPath, Query as UrlQuery, State};
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use koechel_api::client::Client;
use koechel_api::{
    AlbumDetail, ArtistDetail, CandidateDetail, CandidateList, AddRequest, AddStatus, CollectionRelease, Coverage, ErrorBody, IdentifyRequest, ProjectOutcome, SyncStatus, UpdateStatus, InventorySettings, InventorySettingsChange, MatchStatus, ParkChange, ParkMark, ParkRequest, Progress, RecordingDetail, Query, Results, ScanRequest,
    ScanStatus, Strength, Suggestion, UnparkRequest, WorkDetail,
};
use tokio::net::TcpListener;
use tower_http::services::ServeDir;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::candidates::MatchRunner;
use crate::collection::{self, Collection, Scanner};
use crate::covers;
use crate::ingest::{self, AddRunner, UpdateRunner};
use crate::releases::Refused;
use crate::mbdata;
use crate::query::Engine;
use crate::subgraph;
use crate::sync::{self, SyncRunner};

/// The databases to serve. Endpoints whose database is missing answer 503.
#[derive(Clone, Default)]
pub struct Databases {
    /// `kv.sqlite`; created empty if missing.
    pub db: Option<PathBuf>,
    /// `collection.sqlite`, next to `collection.yaml`; both created when
    /// first used.
    pub collection: Option<PathBuf>,
    /// MusicBrainz, for matching.
    pub mb: Option<mbdata::Source>,
    /// MusicBrainz, for projecting the added releases.
    pub subgraph: Option<subgraph::Source>,
    /// Directory of the downloaded cover images.
    pub covers: Option<PathBuf>,
}

#[derive(Clone)]
struct App {
    db: Option<Arc<PathBuf>>,
    collection: Option<Arc<PathBuf>>,
    covers: Option<Arc<PathBuf>>,
    scanner: Option<Scanner>,
    matcher: Option<MatchRunner>,
    updater: Option<UpdateRunner>,
    adder: Option<AddRunner>,
    syncer: Option<SyncRunner>,
}

impl App {
    fn new(dbs: &Databases) -> Self {
        let scanner = dbs.collection.as_deref().map(Scanner::new);
        let matcher = dbs.collection.as_deref().zip(dbs.mb.as_ref()).map(|(c, mb)| MatchRunner::new(c, mb));
        let projecting = Arc::default();
        Self {
            db: dbs.db.clone().map(Arc::new),
            collection: dbs.collection.clone().map(Arc::new),
            covers: dbs.covers.clone().map(Arc::new),
            updater: scanner.clone().map(|s| UpdateRunner::new(s, matcher.clone())),
            adder: dbs.collection.as_deref().zip(dbs.db.as_deref()).map(|(c, db)| {
                AddRunner::new(c, db, dbs.subgraph.as_ref(), dbs.covers.as_deref(), Arc::clone(&projecting))
            }),
            syncer: dbs.collection.as_deref().zip(dbs.db.as_deref()).map(|(c, db)| {
                SyncRunner::new(c, db, dbs.subgraph.as_ref(), Arc::clone(&projecting))
            }),
            scanner,
            matcher,
        }
    }

    fn adder(&self) -> std::result::Result<AddRunner, ApiError> {
        let missing = match self.collection {
            Some(_) => ApiError(StatusCode::SERVICE_UNAVAILABLE, "the server has no music database".into()),
            None => no_collection(),
        };
        self.adder.clone().ok_or(missing)
    }

    fn syncer(&self) -> std::result::Result<SyncRunner, ApiError> {
        let missing = match self.collection {
            Some(_) => ApiError(StatusCode::SERVICE_UNAVAILABLE, "the server has no music database".into()),
            None => no_collection(),
        };
        self.syncer.clone().ok_or(missing)
    }

    /// Fails with 409 if adding runs.
    fn ensure_not_adding(&self) -> std::result::Result<(), ApiError> {
        match self.adder.as_ref().is_some_and(|a| a.status().running) {
            true => Err(ApiError(StatusCode::CONFLICT, "adding is running".into())),
            false => Ok(()),
        }
    }

    fn updater(&self) -> std::result::Result<UpdateRunner, ApiError> {
        self.updater.clone().ok_or_else(no_collection)
    }

    /// The releases in the music database.
    fn searchable(&self) -> std::collections::HashSet<String> {
        self.db.as_deref().map(|db| ingest::searchable(db)).unwrap_or_default()
    }

    fn matcher(&self) -> std::result::Result<MatchRunner, ApiError> {
        let missing = match self.collection {
            Some(_) => ApiError(StatusCode::SERVICE_UNAVAILABLE, "the server has no MusicBrainz database".into()),
            None => no_collection(),
        };
        self.matcher.clone().ok_or(missing)
    }

    fn scanner(&self) -> std::result::Result<Scanner, ApiError> {
        self.scanner.clone().ok_or_else(no_collection)
    }
}

fn no_collection() -> ApiError {
    ApiError(StatusCode::SERVICE_UNAVAILABLE, "the server has no collection database".into())
}

/// An error response with an [`ErrorBody`].
struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(ErrorBody { error: self.1 })).into_response()
    }
}

impl From<JsonRejection> for ApiError {
    fn from(r: JsonRejection) -> Self {
        ApiError(r.status(), r.body_text())
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        let status = if e.is::<ingest::NoMirror>() {
            StatusCode::SERVICE_UNAVAILABLE
        } else if e.is::<sync::Conflict>() {
            StatusCode::CONFLICT
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        };
        ApiError(status, format!("{e:#}"))
    }
}

type ApiResult<T> = std::result::Result<Json<T>, ApiError>;

/// Run `f` against a fresh engine on a blocking thread.
async fn with_engine<T: Send + 'static>(
    app: App,
    f: impl FnOnce(&Engine) -> Result<T> + Send + 'static,
) -> std::result::Result<T, ApiError> {
    let db = app.db.ok_or_else(|| ApiError(StatusCode::SERVICE_UNAVAILABLE, "the server has no music database".into()))?;
    blocking(move || f(&Engine::open(&db)?)).await
}

/// Run `f` against the collection database on a blocking thread.
async fn with_collection<T: Send + 'static>(
    app: App,
    f: impl FnOnce(&mut Collection) -> Result<T> + Send + 'static,
) -> std::result::Result<T, ApiError> {
    let path = app.collection.ok_or_else(no_collection)?;
    blocking(move || f(&mut Collection::open(&path)?)).await
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> std::result::Result<T, ApiError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(ApiError::from)
}

#[derive(OpenApi)]
#[openapi(info(
    title = "Köchel API",
    description = "The API of Köchel, the music organizer with classical music superpowers.

Searching is stateless: every request carries the whole selection state (pills, free text, grouping) \
and gets complete results; there are no sessions and no pagination. Queries are `POST`ed with a \
JSON body because pills nest; entities are `GET` by kind and MBID-derived id, and their contents \
do not depend on the query.

The inventory records the user's audio files. It is durable state of the server; the audio files \
themselves are never written to.

Errors carry an `ErrorBody`. This document is served at `GET /api/openapi.json`."
))]
struct ApiDoc;

/// Suggestions completing the trailing words of the query's text.
///
/// The pill entities with a name matching the last word, or the last few
/// words together (every word starts a word of one name, case- and
/// diacritic-insensitive), that co-occur with a result of the query with
/// those words removed: picking one never empties the
/// result list. They are artists, works and albums. Pills already in the query are not suggested, nor are artists who are
/// side performers wherever the collection credits them.
#[utoipa::path(
    post,
    path = "/api/suggest",
    request_body = Query,
    responses(
        (status = 200, description = "Suggestions: those matching more words first; among those, artists that match only as side performers last, then the most frequent, then by name", body = Vec<Suggestion>),
        (status = "4XX", description = "Malformed request", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn suggest(
    State(app): State<App>,
    body: std::result::Result<Json<Query>, JsonRejection>,
) -> ApiResult<Vec<Suggestion>> {
    let Json(query) = body?;
    Ok(Json(with_engine(app, move |e| e.suggest(&query)).await?))
}

/// The results of a query.
///
/// The recordings and albums that match every pill and every word of the
/// text. A pill or word matches
/// - by an artist: the recordings and albums crediting them, including as
///   composer or lyricist of what is performed (an album credits whom its own
///   credit names and whoever is credited on all its recordings);
/// - by a work: the recordings of it or of works that are part of it;
/// - by an album: the album, and the recordings it contains;
/// - by a recording (words only): the recording.
///
/// They are grouped by the keys of `grouping`; a repeated key, like a
/// repeated level in `sort`, is an error. A recording's performers are the
/// main ones, without pills. Direct results come before indirect ones, in
/// any order. Results without a key are at the end of their level, grouped
/// by the remaining keys. Grouped by album with an album pill,
/// only that album is a group.
///
/// A matching album is a group of its matching recordings wherever it is
/// listed. Without the album key in the grouping, it is listed only if none
/// of its recordings is listed as a direct result.
///
/// Ungrouped, a matching album stands for a recording on it, which is listed
/// only in the album, if the recording matches some word only by an album's
/// title, if the album is a pill, or if it is a single track and everything
/// on the album matches.
#[utoipa::path(
    post,
    path = "/api/results",
    request_body = Query,
    responses(
        (status = 200, description = "Results", body = Results),
        (status = "4XX", description = "Malformed request", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn results(
    State(app): State<App>,
    body: std::result::Result<Json<Query>, JsonRejection>,
) -> ApiResult<Results> {
    let Json(query) = body?;
    if (1..query.grouping.len()).any(|i| query.grouping[..i].contains(&query.grouping[i])) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "a key is repeated in `grouping`".into()));
    }
    if (1..query.sort.len()).any(|i| query.sort[..i].iter().any(|s| s.level == query.sort[i].level)) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "a level is repeated in `sort`".into()));
    }
    Ok(Json(with_engine(app, move |e| e.results(&query)).await?))
}

/// 404 for an entity that does not exist.
fn found<T>(kind: &str, id: &str, entity: Option<T>) -> ApiResult<T> {
    entity.map(Json).ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("no {kind} with id {id}")))
}

/// A recording by id.
///
/// Its tracks and the albums it is owned on.
#[utoipa::path(
    get,
    path = "/api/recordings/{id}",
    params(("id" = String, Path, description = "Recording id, as in its result row")),
    responses(
        (status = 200, body = RecordingDetail),
        (status = 404, description = "No such recording", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn recording(State(app): State<App>, UrlPath(id): UrlPath<String>) -> ApiResult<RecordingDetail> {
    let key = id.clone();
    found("recording", &id, with_engine(app, move |e| e.recording(&key)).await?)
}

/// An album by MBID.
///
/// Its recordings, as rows of the same form as in results.
#[utoipa::path(
    get,
    path = "/api/albums/{id}",
    params(("id" = String, Path, description = "Album (release group) MBID")),
    responses(
        (status = 200, body = AlbumDetail),
        (status = 404, description = "No such album", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn album(State(app): State<App>, UrlPath(id): UrlPath<String>) -> ApiResult<AlbumDetail> {
    let key = id.clone();
    found("album", &id, with_engine(app, move |e| e.album(&key)).await?)
}

/// An artist by MBID.
///
/// For instance, to show a pill restored from its id.
#[utoipa::path(
    get,
    path = "/api/artists/{id}",
    params(("id" = String, Path, description = "Artist MBID")),
    responses(
        (status = 200, body = ArtistDetail),
        (status = 404, description = "No such artist", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn artist(State(app): State<App>, UrlPath(id): UrlPath<String>) -> ApiResult<ArtistDetail> {
    let key = id.clone();
    found("artist", &id, with_engine(app, move |e| e.artist(&key)).await?)
}

/// A work by MBID.
///
/// For instance, to show a pill restored from its id.
#[utoipa::path(
    get,
    path = "/api/works/{id}",
    params(("id" = String, Path, description = "Work MBID")),
    responses(
        (status = 200, body = WorkDetail),
        (status = 404, description = "No such work", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn work(State(app): State<App>, UrlPath(id): UrlPath<String>) -> ApiResult<WorkDetail> {
    let key = id.clone();
    found("work", &id, with_engine(app, move |e| e.work(&key)).await?)
}

#[derive(serde::Deserialize)]
struct CoverParams {
    size: Option<u32>,
}

/// A front cover image.
///
/// The image of an id never changes.
#[utoipa::path(
    get,
    path = "/api/covers/{id}",
    params(
        ("id" = i64, Path, description = "Cover id, as in an album's `cover`"),
        ("size" = Option<u32>, Query, description = "Width of the thumbnail in pixels: 250 (the default) or 500"),
    ),
    responses(
        (status = 200, description = "The image", body = Vec<u8>, content_type = "image/jpeg"),
        (status = 400, description = "Unknown size", body = ErrorBody),
        (status = 404, description = "The server does not have this image", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn cover(
    State(app): State<App>,
    UrlPath(id): UrlPath<i64>,
    UrlQuery(params): UrlQuery<CoverParams>,
) -> std::result::Result<Response, ApiError> {
    let size = params.size.unwrap_or(covers::SIZES[0]);
    if !covers::SIZES.contains(&size) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "unknown size".into()));
    }
    let missing = || ApiError(StatusCode::NOT_FOUND, format!("no image of cover {id}"));
    let path = covers::file(app.covers.as_deref().ok_or_else(missing)?, id, size);
    let image = blocking(move || match std::fs::read(&path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    })
    .await?
    .ok_or_else(missing)?;
    let headers = [(CONTENT_TYPE, "image/jpeg"), (CACHE_CONTROL, "max-age=31536000, immutable")];
    Ok((headers, image).into_response())
}

/// The inventory settings.
#[utoipa::path(
    get,
    path = "/api/inventory/settings",
    responses(
        (status = 200, body = InventorySettings),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn inventory_settings(State(app): State<App>) -> ApiResult<InventorySettings> {
    Ok(Json(with_collection(app, |c| c.settings()).await?))
}

/// Replace the inventory settings.
///
/// Roots are identified by name. A root given with another path is moved
/// there: its files and parks follow, and the next scan finds them unchanged.
/// A removed root's files are forgotten; if parks or files of releases lie
/// in it, removing it needs `force` and drops them, a release as a whole. A root's path must exist unless it is
/// unchanged.
///
/// Takes effect on reports at once, on the files known with the next scan.
#[utoipa::path(
    put,
    path = "/api/inventory/settings",
    request_body = InventorySettingsChange,
    responses(
        (status = 200, description = "The settings, with symbolic links in paths resolved", body = InventorySettings),
        (status = 409, description = "A root to remove holds parks or files of releases, and `force` is not set; the message says what it holds", body = ErrorBody),
        (status = "4XX", description = "Malformed request, or a root that does not fit", body = ErrorBody),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn set_inventory_settings(
    State(app): State<App>,
    body: std::result::Result<Json<InventorySettingsChange>, JsonRejection>,
) -> ApiResult<InventorySettings> {
    let Json(change) = body?;
    let result = with_collection(app, move |c| {
        let settings = match collection::canonical(&change.roots, &c.settings()?) {
            Ok(s) => s,
            Err(e) => return Ok(Err(ApiError(StatusCode::BAD_REQUEST, e))),
        };
        Ok(match c.set_settings(&settings, change.force)? {
            Ok(()) => Ok(settings),
            Err(e) => Err(ApiError(StatusCode::CONFLICT, e)),
        })
    })
    .await?;
    Ok(Json(result?))
}

/// Start a scan of the inventory's directories.
///
/// It runs in the background. Interrupted scans lose nothing: the next one
/// continues.
#[utoipa::path(
    post,
    path = "/api/inventory/scan",
    request_body = ScanRequest,
    responses(
        (status = 202, description = "Started", body = ScanStatus),
        (status = 409, description = "A scan is running", body = ErrorBody),
        (status = "4XX", description = "Malformed request", body = ErrorBody),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn start_scan(
    State(app): State<App>,
    body: std::result::Result<Json<ScanRequest>, JsonRejection>,
) -> std::result::Result<(StatusCode, Json<ScanStatus>), ApiError> {
    let Json(request) = body?;
    let scanner = app.scanner()?;
    if !scanner.start(request.full) {
        return Err(ApiError(StatusCode::CONFLICT, "a scan is running".into()));
    }
    Ok((StatusCode::ACCEPTED, Json(blocking(move || scanner.status()).await?)))
}

/// The progress or outcome of the scan.
#[utoipa::path(
    get,
    path = "/api/inventory/scan",
    responses(
        (status = 200, body = ScanStatus),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn scan_status(State(app): State<App>) -> ApiResult<ScanStatus> {
    let scanner = app.scanner()?;
    Ok(Json(blocking(move || scanner.status()).await?))
}

#[derive(serde::Deserialize)]
struct CoverageParams {
    path: Option<String>,
}

/// How much of the inventory is identified.
///
/// Of the files that existed at the last scan, for a directory and each of
/// its subdirectories.
#[utoipa::path(
    get,
    path = "/api/inventory/coverage",
    params(("path" = Option<String>, Query, description = "A directory; left out for the whole inventory")),
    responses(
        (status = 200, body = Coverage),
        (status = 404, description = "Not a directory of the inventory", body = ErrorBody),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn coverage(State(app): State<App>, UrlQuery(params): UrlQuery<CoverageParams>) -> ApiResult<Coverage> {
    let path = params.path.clone();
    with_collection(app, move |c| c.coverage(path.as_deref())).await?.map(Json).ok_or_else(|| {
        ApiError(StatusCode::NOT_FOUND, format!("no directory {} in the inventory", params.path.unwrap_or_default()))
    })
}

/// Where the inventory stands in ingestion.
///
/// Of the files that existed at the last scan, for a directory and each of
/// its subdirectories: how many are proposed in candidates of the last match,
/// by strength, and how many are not, are parked or could not be read, each with
/// their total length and size.
#[utoipa::path(
    get,
    path = "/api/inventory/progress",
    params(("path" = Option<String>, Query, description = "A directory; left out for the whole inventory")),
    responses(
        (status = 200, body = Progress),
        (status = 404, description = "Not a directory of the inventory", body = ErrorBody),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn progress(State(app): State<App>, UrlQuery(params): UrlQuery<CoverageParams>) -> ApiResult<Progress> {
    let path = params.path.clone();
    with_collection(app, move |c| c.progress(path.as_deref())).await?.map(Json).ok_or_else(|| {
        ApiError(StatusCode::NOT_FOUND, format!("no directory {} in the inventory", params.path.unwrap_or_default()))
    })
}

/// Park files and directories.
///
/// Nothing is proposed for parked files until they are unparked. The mark on a
/// directory also applies to files that appear in it later. The mark nearest
/// to a file counts: below a parked directory, something can be unparked, and
/// vice versa. Parked files are still scanned.
#[utoipa::path(
    post,
    path = "/api/inventory/park",
    request_body = ParkRequest,
    responses(
        (status = 200, body = ParkChange),
        (status = "4XX", description = "Malformed request, or a path that does not fit; nothing is changed", body = ErrorBody),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn park(
    State(app): State<App>,
    body: std::result::Result<Json<ParkRequest>, JsonRejection>,
) -> ApiResult<ParkChange> {
    let Json(request) = body?;
    let change = with_collection(app, move |c| c.park(&request)).await?;
    change.map(Json).map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))
}

/// Unpark files and directories.
///
/// Takes effect at once, without a scan. Marks on what lies below stay unless
/// `clear_below` is set.
#[utoipa::path(
    post,
    path = "/api/inventory/unpark",
    request_body = UnparkRequest,
    responses(
        (status = 200, body = ParkChange),
        (status = "4XX", description = "Malformed request, or a path that does not fit; nothing is changed", body = ErrorBody),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn unpark(
    State(app): State<App>,
    body: std::result::Result<Json<UnparkRequest>, JsonRejection>,
) -> ApiResult<ParkChange> {
    let Json(request) = body?;
    let change = with_collection(app, move |c| c.unpark(&request)).await?;
    change.map(Json).map_err(|e| ApiError(StatusCode::BAD_REQUEST, e))
}

/// What is parked.
///
/// All marks, including those that unpark a path in a parked directory.
#[utoipa::path(
    get,
    path = "/api/inventory/parked",
    responses(
        (status = 200, body = Vec<ParkMark>),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn parked(State(app): State<App>) -> ApiResult<Vec<ParkMark>> {
    Ok(Json(with_collection(app, |c| c.park_marks()).await?))
}

/// Update the files: scan the inventory's directories, then match them.
///
/// It runs in the background. The match follows only if the scan succeeded
/// and the server has a MusicBrainz database.
#[utoipa::path(
    post,
    path = "/api/update",
    request_body = ScanRequest,
    responses(
        (status = 202, description = "Started", body = UpdateStatus),
        (status = 409, description = "An update or a scan is running", body = ErrorBody),
        (status = "4XX", description = "Malformed request", body = ErrorBody),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn start_update(
    State(app): State<App>,
    body: std::result::Result<Json<ScanRequest>, JsonRejection>,
) -> std::result::Result<(StatusCode, Json<UpdateStatus>), ApiError> {
    let Json(request) = body?;
    let updater = app.updater()?;
    if !updater.start(request.full) {
        return Err(ApiError(StatusCode::CONFLICT, "an update or a scan is running".into()));
    }
    Ok((StatusCode::ACCEPTED, Json(blocking(move || updater.status()).await?)))
}

/// The progress or outcome of the update of the files.
#[utoipa::path(
    get,
    path = "/api/update",
    responses(
        (status = 200, body = UpdateStatus),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn update_status(State(app): State<App>) -> ApiResult<UpdateStatus> {
    let updater = app.updater()?;
    Ok(Json(blocking(move || updater.status()).await?))
}

/// Start matching the files of the inventory to releases.
///
/// It runs in the background and replaces all candidates at its end. Parked
/// files are left out.
#[utoipa::path(
    post,
    path = "/api/match",
    responses(
        (status = 202, description = "Started", body = MatchStatus),
        (status = 409, description = "A match is running", body = ErrorBody),
        (status = 503, description = "The server has no collection database or no MusicBrainz database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn start_match(State(app): State<App>) -> std::result::Result<(StatusCode, Json<MatchStatus>), ApiError> {
    let runner = app.matcher()?;
    if !runner.start() {
        return Err(ApiError(StatusCode::CONFLICT, "a match is running".into()));
    }
    Ok((StatusCode::ACCEPTED, Json(runner.status())))
}

/// The progress or outcome of the match.
#[utoipa::path(
    get,
    path = "/api/match",
    responses(
        (status = 200, body = MatchStatus),
        (status = 503, description = "The server has no collection database or no MusicBrainz database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn match_status(State(app): State<App>) -> ApiResult<MatchStatus> {
    Ok(Json(app.matcher()?.status()))
}

#[derive(serde::Deserialize)]
struct CandidateParams {
    strengths: Option<String>,
    path: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
}

/// The candidates found by the last match.
///
/// Candidates with files that are parked or gone are hidden. A file can be in
/// several candidates.
#[utoipa::path(
    get,
    path = "/api/candidates",
    params(
        ("strengths" = Option<String>, Query, description = "Only these strengths, comma-separated, e.g. `unique,ambiguous`"),
        ("path" = Option<String>, Query, description = "Only those with a file in this directory, or with this file"),
        ("limit" = Option<usize>, Query, description = "At most this many; all if absent"),
        ("offset" = Option<usize>, Query, description = "Skip this many"),
    ),
    responses(
        (status = 200, body = CandidateList),
        (status = 400, description = "Unknown strength", body = ErrorBody),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn candidates(State(app): State<App>, UrlQuery(params): UrlQuery<CandidateParams>) -> ApiResult<CandidateList> {
    let strengths = params.strengths.unwrap_or_default();
    let strengths: Option<Vec<Strength>> = strengths.split(',').filter(|s| !s.is_empty()).map(Strength::parse).collect();
    let strengths = strengths.ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "unknown strength".into()))?;
    let (limit, offset) = (params.limit, params.offset.unwrap_or(0));
    Ok(Json(with_collection(app, move |c| c.candidates(&strengths, params.path.as_deref(), limit, offset)).await?))
}

/// A candidate with the releases that fit, and their files.
#[utoipa::path(
    get,
    path = "/api/candidates/{id}",
    params(("id" = i64, Path, description = "Candidate id, as listed")),
    responses(
        (status = 200, body = CandidateDetail),
        (status = 404, description = "No such candidate, or it is hidden", body = ErrorBody),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn candidate(State(app): State<App>, UrlPath(id): UrlPath<i64>) -> ApiResult<CandidateDetail> {
    found("candidate", &id.to_string(), with_collection(app, move |c| c.candidate(id)).await?)
}

impl From<Refused> for ApiError {
    fn from(r: Refused) -> Self {
        match r {
            Refused::NotFound(e) => ApiError(StatusCode::NOT_FOUND, e),
            Refused::Invalid(e) => ApiError(StatusCode::BAD_REQUEST, e),
            Refused::Conflict(e) => ApiError(StatusCode::CONFLICT, e),
        }
    }
}

/// Take the files of a candidate as one of its releases.
///
/// The release becomes part of the collection, identified: each of its MB
/// tracks with the candidate's file for it. Its files are no longer matched,
/// nor in other candidates.
#[utoipa::path(
    post,
    path = "/api/candidates/{id}/identify",
    params(("id" = i64, Path, description = "Candidate id, as listed")),
    request_body = IdentifyRequest,
    responses(
        (status = 200, body = CollectionRelease),
        (status = 404, description = "No such candidate, or it is hidden", body = ErrorBody),
        (status = 409, description = "The release, or one of the files, is in the collection already", body = ErrorBody),
        (status = "4XX", description = "Malformed request, or a release that is not one of the candidate's", body = ErrorBody),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn identify(
    State(app): State<App>,
    UrlPath(id): UrlPath<i64>,
    body: std::result::Result<Json<IdentifyRequest>, JsonRejection>,
) -> ApiResult<CollectionRelease> {
    let Json(request) = body?;
    Ok(Json(with_collection(app, move |c| c.identify(id, &request.release_id)).await??))
}

/// The releases of the collection, in the order they were identified.
#[utoipa::path(
    get,
    path = "/api/releases",
    responses(
        (status = 200, body = Vec<CollectionRelease>),
        (status = 503, description = "The server has no collection database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn releases(State(app): State<App>) -> ApiResult<Vec<CollectionRelease>> {
    let searchable = app.searchable();
    Ok(Json(with_collection(app, move |c| c.releases(&searchable)).await?))
}

/// Add releases of the collection to the music database.
///
/// They are added at once, and a job in the background takes them into the
/// music database: it reads the added releases from MusicBrainz and rebuilds
/// the music database. Adding while
/// it runs makes it run once more. Adding an added release changes nothing.
///
/// Adding is refused while MusicBrainz has changed since the music database
/// was built, or a sync runs or is pending (`GET /api/sync`). The job fails
/// for the same reason if MusicBrainz changes before it reads it; the
/// releases stay added then.
#[utoipa::path(
    post,
    path = "/api/releases/add",
    request_body = AddRequest,
    responses(
        (status = 200, description = "The releases, added", body = Vec<CollectionRelease>),
        (status = 404, description = "A release is not in the collection; none is added", body = ErrorBody),
        (status = 409, description = "MusicBrainz has changed since the music database was built, or a sync runs or is pending; none is added", body = ErrorBody),
        (status = "4XX", description = "Malformed request", body = ErrorBody),
        (status = 503, description = "The server has no collection database or no music database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn add(
    State(app): State<App>,
    body: std::result::Result<Json<AddRequest>, JsonRejection>,
) -> ApiResult<Vec<CollectionRelease>> {
    let Json(request) = body?;
    let adder = app.adder()?;
    let syncer = app.syncer()?;
    blocking(move || syncer.ensure_can_add()).await?;
    let searchable = app.searchable();
    let added = with_collection(app, move |c| c.add(&request.release_ids, &searchable)).await??;
    adder.start();
    Ok(Json(added))
}

/// The progress or outcome of taking the added releases into the music database.
#[utoipa::path(
    get,
    path = "/api/releases/add",
    responses(
        (status = 200, body = AddStatus),
        (status = 503, description = "The server has no collection database or no music database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn add_status(State(app): State<App>) -> ApiResult<AddStatus> {
    Ok(Json(app.adder()?.status()))
}

/// Rebuild the music database from the added releases and MusicBrainz.
///
/// Searches see the new database once it is complete. If MusicBrainz has
/// changed since the music database was built, the rebuild is a sync: it
/// replaces the music database only if the collection is unchanged, and is
/// pending otherwise.
#[utoipa::path(
    post,
    path = "/api/project",
    responses(
        (status = 200, body = ProjectOutcome),
        (status = 409, description = "Adding or a sync is running", body = ErrorBody),
        (status = 503, description = "The server has no collection database or no music database, or there are added releases and it has no MusicBrainz database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn project(State(app): State<App>) -> ApiResult<ProjectOutcome> {
    let syncer = app.syncer()?;
    app.ensure_not_adding()?;
    Ok(Json(blocking(move || syncer.project()).await?))
}

/// Whether MusicBrainz has changed since the music database was built, and
/// the state of the sync.
#[utoipa::path(
    get,
    path = "/api/sync",
    responses(
        (status = 200, body = SyncStatus),
        (status = 503, description = "The server has no collection database or no music database", body = ErrorBody),
        (status = 500, description = "Internal error, e.g. MusicBrainz is not reachable", body = ErrorBody),
    )
)]
async fn sync_status(State(app): State<App>) -> ApiResult<SyncStatus> {
    let syncer = app.syncer()?;
    Ok(Json(blocking(move || syncer.status()).await?))
}

/// Start a sync: a job in the background reads the added releases from
/// MusicBrainz and builds a new music database.
///
/// If the collection is unchanged, it replaces the music database; otherwise
/// it is pending until accepted. A sync drops the pending one.
#[utoipa::path(
    post,
    path = "/api/sync",
    responses(
        (status = 200, body = SyncStatus),
        (status = 409, description = "Adding or a sync is running", body = ErrorBody),
        (status = 503, description = "The server has no collection database or no music database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn start_sync(State(app): State<App>) -> ApiResult<SyncStatus> {
    let syncer = app.syncer()?;
    app.ensure_not_adding()?;
    if !syncer.start() {
        return Err(ApiError(StatusCode::CONFLICT, "a sync is running".into()));
    }
    Ok(Json(blocking(move || syncer.status()).await?))
}

/// Put the music database of the pending sync in use.
#[utoipa::path(
    post,
    path = "/api/sync/accept",
    responses(
        (status = 200, description = "The state after accepting", body = SyncStatus),
        (status = 409, description = "No sync is pending, or one is running", body = ErrorBody),
        (status = 503, description = "The server has no collection database or no music database", body = ErrorBody),
        (status = 500, description = "Internal error", body = ErrorBody),
    )
)]
async fn accept_sync(State(app): State<App>) -> ApiResult<SyncStatus> {
    let syncer = app.syncer()?;
    let status = blocking(move || {
        Ok(match syncer.accept()? {
            Some(_) => Some(syncer.status()?),
            None => None,
        })
    })
    .await?;
    Ok(Json(status.ok_or_else(|| ApiError(StatusCode::CONFLICT, "no sync is pending".into()))?))
}

/// The API's router and spec, from the same route list.
fn api() -> (Router<App>, utoipa::openapi::OpenApi) {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(suggest))
        .routes(routes!(results))
        .routes(routes!(recording))
        .routes(routes!(album))
        .routes(routes!(artist))
        .routes(routes!(work))
        .routes(routes!(cover))
        .routes(routes!(inventory_settings, set_inventory_settings))
        .routes(routes!(start_scan, scan_status))
        .routes(routes!(coverage))
        .routes(routes!(progress))
        .routes(routes!(park))
        .routes(routes!(unpark))
        .routes(routes!(parked))
        .routes(routes!(start_update, update_status))
        .routes(routes!(start_match, match_status))
        .routes(routes!(candidates))
        .routes(routes!(candidate))
        .routes(routes!(identify))
        .routes(routes!(releases))
        .routes(routes!(add, add_status))
        .routes(routes!(project))
        .routes(routes!(sync_status, start_sync))
        .routes(routes!(accept_sync))
        .split_for_parts()
}

/// The OpenAPI spec of the API, as committed in `crates/api/openapi.json`.
pub fn openapi() -> utoipa::openapi::OpenApi {
    api().1
}

/// [`openapi`] as the pretty-printed JSON of the committed file.
pub fn openapi_json() -> String {
    let mut json = openapi().to_pretty_json().expect("serializing the OpenAPI spec");
    json.push('\n');
    json
}

pub fn router(dbs: &Databases) -> Router {
    let (router, spec) = api();
    router
        .route("/api/openapi.json", get(move || async move { Json(spec) }))
        .with_state(App::new(dbs))
}

async fn bind(dbs: &Databases, addr: SocketAddr) -> Result<(TcpListener, Router)> {
    if let Some(db) = &dbs.db {
        if !db.exists() {
            crate::project::empty(db).with_context(|| format!("creating {}", db.display()))?;
        }
        Engine::open(db)?; // fail at startup, not on the first request
    }
    let listener = TcpListener::bind(addr).await.with_context(|| format!("binding {addr}"))?;
    Ok((listener, router(dbs)))
}

/// Serve until killed; with `web`, also the web frontend built there, on the
/// paths that are not the API's (D40).
pub fn serve(dbs: &Databases, addr: SocketAddr, web: Option<&Path>) -> Result<()> {
    if let Some(dir) = web {
        anyhow::ensure!(dir.join("index.html").is_file(), "no web frontend (index.html) in {}", dir.display());
    }
    tokio::runtime::Runtime::new()?.block_on(async {
        let (listener, mut app) = bind(dbs, addr).await?;
        if let Some(dir) = web {
            app = app.fallback_service(ServeDir::new(dir));
        }
        for path in [&dbs.db, &dbs.collection].into_iter().flatten() {
            eprintln!("serving {}", path.display());
        }
        eprintln!("on http://{}", listener.local_addr()?);
        axum::serve(listener, app).await?;
        Ok(())
    })
}

/// Start serving on a background thread (lives until the process exits) and
/// return the bound address; `addr` may use port 0. For tests and clients
/// that bring their own server (see [`connect`]).
pub fn spawn(dbs: &Databases, addr: SocketAddr) -> Result<SocketAddr> {
    let rt = tokio::runtime::Runtime::new()?;
    let (listener, app) = rt.block_on(bind(dbs, addr))?;
    let local = listener.local_addr()?;
    std::thread::spawn(move || rt.block_on(async { axum::serve(listener, app).await }));
    Ok(local)
}

/// A client for `server` (a base URL) if given, else for a server on `dbs`
/// started in-process on a random localhost port: what `kv` does
/// by default, so it needs no running `kv serve` and still goes through HTTP.
pub fn connect(server: Option<String>, dbs: &Databases) -> Result<Client> {
    let url = match server {
        Some(url) => url,
        None if dbs.db.is_none() && dbs.collection.is_none() => {
            anyhow::bail!("no data: pass --server <url>, or --home <directory> (or set KOECHEL_HOME)")
        }
        None => format!("http://{}", spawn(dbs, "127.0.0.1:0".parse()?)?),
    };
    Ok(Client::new(url))
}
