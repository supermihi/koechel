//! The Köchel HTTP API (decisions D23): the request and response
//! types, shared by the server (`kv serve`), its clients and tests.
//!
//! The endpoints are specified in `openapi.json` next to this crate's
//! manifest, generated from the server (`kv openapi`) and the single source
//! of truth for the API. The doc comments of these types are its schema
//! descriptions.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[cfg(feature = "client")]
pub mod client;

/// What results can be grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum GroupKey {
    Album,
    Work,
    Composer,
    Performer,
}

impl GroupKey {
    pub const ALL: [GroupKey; 4] = [GroupKey::Album, GroupKey::Work, GroupKey::Composer, GroupKey::Performer];

    pub fn as_str(self) -> &'static str {
        match self {
            GroupKey::Album => "album",
            GroupKey::Work => "work",
            GroupKey::Composer => "composer",
            GroupKey::Performer => "performer",
        }
    }

    /// The key's one-letter abbreviation, for keyboards.
    pub fn letter(self) -> char {
        self.as_str().chars().next().expect("keys have names")
    }

    /// Whether its groups' keys are artists.
    pub fn is_artist(self) -> bool {
        match self {
            GroupKey::Composer | GroupKey::Performer => true,
            GroupKey::Album | GroupKey::Work => false,
        }
    }
}

/// The kinds of entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityKind {
    Artist,
    Work,
    Album,
    Performance,
}

impl EntityKind {
    pub const ALL: [EntityKind; 4] = [EntityKind::Artist, EntityKind::Work, EntityKind::Album, EntityKind::Performance];

    pub fn as_str(self) -> &'static str {
        match self {
            EntityKind::Artist => "artist",
            EntityKind::Work => "work",
            EntityKind::Album => "album",
            EntityKind::Performance => "performance",
        }
    }
}

impl FromStr for EntityKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        EntityKind::ALL.into_iter().find(|k| k.as_str() == s).ok_or_else(|| format!("unknown entity kind `{s}`"))
    }
}

/// Identifies an entity; written `kind:id`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityKey {
    pub kind: EntityKind,
    pub id: String,
}

impl fmt::Display for EntityKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.kind.as_str(), self.id)
    }
}

/// A constraint in the selection state: an artist, work or album, by MBID.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
pub enum Pill {
    Artist(String),
    Work(String),
    Album(String),
}

impl Pill {
    pub fn kind(&self) -> EntityKind {
        match self {
            Pill::Artist(_) => EntityKind::Artist,
            Pill::Work(_) => EntityKind::Work,
            Pill::Album(_) => EntityKind::Album,
        }
    }

    /// The entity's MBID.
    pub fn id(&self) -> &str {
        match self {
            Pill::Artist(id) | Pill::Work(id) | Pill::Album(id) => id,
        }
    }

    pub fn key(&self) -> EntityKey {
        EntityKey { kind: self.kind(), id: self.id().to_string() }
    }

    /// The pill for an entity; `None` for a performance, which is no pill.
    pub fn new(kind: EntityKind, id: String) -> Option<Self> {
        match kind {
            EntityKind::Artist => Some(Pill::Artist(id)),
            EntityKind::Work => Some(Pill::Work(id)),
            EntityKind::Album => Some(Pill::Album(id)),
            EntityKind::Performance => None,
        }
    }
}

impl FromStr for Pill {
    type Err = String;

    /// `artist:<mbid>`, `work:<mbid>` or `album:<mbid>`.
    fn from_str(s: &str) -> Result<Self, String> {
        s.split_once(':')
            .and_then(|(kind, id)| Pill::new(kind.parse().ok()?, id.to_string()))
            .ok_or_else(|| format!("pill must be `artist:<mbid>`, `work:<mbid>` or `album:<mbid>`, got `{s}`"))
    }
}

impl fmt::Display for Pill {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.key().fmt(f)
    }
}

/// The selection state: everything a request needs. All fields are optional
/// in JSON, so `{}` is the empty query.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default)]
pub struct Query {
    pub pills: Vec<Pill>,
    /// The search field's text: words not turned into pills. Every word
    /// (run of letters and digits) acts as a pill for any entity (artist,
    /// work, album or performance) with a name containing a word that starts
    /// with it. A word of digits only must match a whole word. Suggestions
    /// complete its trailing words.
    pub text: Option<String>,
    /// The keys to group results by, outermost first, each at most once;
    /// empty for an ungrouped list. Within an album, results are in track
    /// order. No effect on suggestions.
    pub grouping: Vec<GroupKey>,
    /// Leave out indirect results: performances that match a word only by the
    /// title of an album, and albums that only contain matches. Never loses a
    /// direct result. No effect on suggestions.
    pub hide_indirect: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ErrorBody {
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Suggestion {
    /// The entity that picking the suggestion makes a pill.
    pub entity: Entity,
    /// The query text once the pill is picked: the text without the trailing
    /// words this suggestion matched (and separators before them). The other
    /// words stay free text.
    pub remaining_text: String,
}

/// Summary of an entity that can be a pill or a group's key, tagged with its
/// kind (`"type"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Entity {
    Artist(ArtistRef),
    Work(WorkRow),
    Album(AlbumRow),
}

impl Entity {
    pub fn pill(&self) -> Pill {
        match self {
            Entity::Artist(a) => Pill::Artist(a.id.clone()),
            Entity::Work(w) => Pill::Work(w.id.clone()),
            Entity::Album(a) => Pill::Album(a.id.clone()),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Entity::Artist(a) => &a.name,
            Entity::Work(w) => &w.title,
            Entity::Album(a) => &a.title,
        }
    }
}

/// An artist by id, with its display name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ArtistRef {
    pub id: String,
    pub name: String,
}

/// Köchel's closed set of credit roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Composer,
    Lyricist,
    Conductor,
    Ensemble,
    Soloist,
    /// An individual performer of a performance without a main conductor or
    /// ensemble, or a performer named in the artist credit without a more
    /// specific role (a band, a leader).
    Performer,
    /// A performer of a recording who is neither in its artist credit nor a
    /// member of a group in it (a guest, session player or sideman).
    Side,
}

impl Role {
    pub const ALL: [Role; 7] = [
        Role::Composer,
        Role::Lyricist,
        Role::Conductor,
        Role::Ensemble,
        Role::Soloist,
        Role::Performer,
        Role::Side,
    ];

    /// The roles of those who perform, in the order in which performers
    /// outside the artist credit are listed.
    pub const PERFORMING: [Role; 4] = [Role::Soloist, Role::Conductor, Role::Ensemble, Role::Performer];

    pub fn is_performing(self) -> bool {
        Role::PERFORMING.contains(&self)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Composer => "composer",
            Role::Lyricist => "lyricist",
            Role::Conductor => "conductor",
            Role::Ensemble => "ensemble",
            Role::Soloist => "soloist",
            Role::Performer => "performer",
            Role::Side => "side",
        }
    }
}

impl FromStr for Role {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        Role::ALL.into_iter().find(|r| r.as_str() == s).ok_or_else(|| format!("unknown role `{s}`"))
    }
}

/// An artist credited in a role. An artist with several roles has one
/// credit per role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Credit {
    pub artist: ArtistRef,
    pub role: Role,
}

// Response fields that are `Option`s are always sent (`null` if absent), so
// the spec marks them required (and nullable); request fields stay optional.

/// The results of a query: a list of groups and results in display order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Results {
    pub nodes: Vec<Node>,
    pub counts: Counts,
}

/// What results hold, each counted once however often it is listed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Counts {
    /// The keys of the top-level groups by the first group key: "3 composers".
    pub groups: u32,
    /// The album results; albums that are only group keys do not count.
    pub albums: u32,
    /// The performance results.
    pub performances: u32,
    /// The indirect albums and performances, including those that
    /// `hide_indirect` leaves out.
    pub indirect: u32,
}

impl Results {
    /// The rows of all results in display order, regardless of grouping; a
    /// result in several groups is repeated.
    pub fn rows(&self) -> Vec<&Row> {
        fn collect<'a>(nodes: &'a [Node], out: &mut Vec<&'a Row>) {
            for n in nodes {
                match n {
                    Node::Group(g) => collect(&g.nodes, out),
                    Node::Result(r) => out.push(&r.row),
                }
            }
        }
        let mut out = vec![];
        collect(&self.nodes, &mut out);
        out
    }
}

/// A group or a result, tagged (`"type"`). Results without a key are at the
/// end of their level, grouped by the remaining keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Node {
    Group(Group),
    Result(ResultNode),
}

/// The results with a common key. Groups may overlap: a result is in every
/// group it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Group {
    /// The key it was grouped by. Results without that key are the nodes of
    /// the level that are not groups by it.
    pub by: GroupKey,
    /// The entities it is a group of: one, or for a group by composer or
    /// performer several artists with the same performances. An album that
    /// is a result itself is not repeated among the nodes.
    pub keys: Vec<Entity>,
    /// Whether the key is an album that is not a result itself and only
    /// contains results. Does not depend on the enclosing groups.
    pub indirect: bool,
    /// The number of distinct matching performances in this group. For an
    /// album, "contains `matches` of `performances`".
    pub matches: u32,
    /// Empty for an album that is a result although none of its performances
    /// is.
    #[cfg_attr(feature = "openapi", schema(no_recursion))]
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ResultNode {
    pub row: Row,
    /// The albums that a performance matches some word by only because of
    /// their titles; empty for a direct result.
    pub via: Vec<AlbumRef>,
}

/// An album by id, with its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AlbumRef {
    pub id: String,
    pub title: String,
}

/// Summary of one result, tagged with its entity kind (`"type"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Row {
    Performance(PerformanceRow),
    Album(AlbumRow),
}

impl Row {
    pub fn id(&self) -> &str {
        match self {
            Row::Performance(p) => &p.id,
            Row::Album(a) => &a.id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PerformanceRow {
    pub id: String,
    /// The work's display name; the first recording's name if it has no work.
    pub work: String,
    /// Everyone the performance credits, composers included, in display
    /// order: show them as they come. The client chooses whom to show.
    pub credits: Vec<Credit>,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub year: Option<i32>,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
    /// Titles of the albums the performance is owned on.
    pub owned_on: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AlbumRow {
    pub id: String,
    pub title: String,
    /// The artist credit as printed.
    pub artist: String,
    /// The artists in the artist credit, in its order.
    pub artists: Vec<ArtistRef>,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub year: Option<i32>,
    /// How many performances the album contains.
    pub performances: u32,
    /// Set when the album is owned only as part of a box set.
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub owned_via: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WorkRow {
    pub id: String,
    pub title: String,
    pub composers: Vec<ArtistRef>,
}

/// An artist: its display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ArtistDetail {
    pub id: String,
    pub name: String,
}

/// A work: its display name. Any work in the collection's data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WorkDetail {
    pub id: String,
    pub name: String,
}

/// A performance: its summary, its recordings (once each, however many
/// copies are owned) and the albums it is owned on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PerformanceDetail {
    pub summary: PerformanceRow,
    pub recordings: Vec<PerformanceRecording>,
    pub owned_on: Vec<OwnedCopy>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PerformanceRecording {
    /// Its work's name relative to the performance's work ("I. Allegro ma
    /// non tanto"); the recording name if it has no work.
    pub title: String,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
}

/// An album: its summary and the tracklist of its earliest owned product.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AlbumDetail {
    pub summary: AlbumRow,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Track {
    pub position: TrackPosition,
    /// As printed on the album.
    pub title: String,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TrackPosition {
    pub disc: i32,
    pub position: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct OwnedCopy {
    pub album: AlbumRef,
    pub tracks: Vec<TrackPosition>,
}

impl PerformanceRow {
    /// Artists credited in any of `roles`, ordered by `roles` first, each once.
    pub fn artists(&self, roles: &[Role]) -> Vec<&ArtistRef> {
        let mut out: Vec<&ArtistRef> = vec![];
        for role in roles {
            for c in self.credits.iter().filter(|c| c.role == *role) {
                if !out.iter().any(|a| a.id == c.artist.id) {
                    out.push(&c.artist);
                }
            }
        }
        out
    }

    pub fn composers(&self) -> Vec<&ArtistRef> {
        self.artists(&[Role::Composer])
    }

    /// The main performers (D32): those with a performing role, in the
    /// server's order (artist-credit order), each once.
    pub fn performers(&self) -> Vec<&ArtistRef> {
        let mut out: Vec<&ArtistRef> = vec![];
        for c in self.credits.iter().filter(|c| c.role.is_performing()) {
            if !out.iter().any(|o| o.id == c.artist.id) {
                out.push(&c.artist);
            }
        }
        out
    }

    /// The side performers (D32): guests, session players, sidemen, in the
    /// server's order, each once.
    pub fn side_performers(&self) -> Vec<&ArtistRef> {
        self.artists(&[Role::Side])
    }
}

/// Which directories the inventory covers, as absolute paths on the server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct InventorySettings {
    /// The directories to scan. They must not contain each other.
    pub roots: Vec<String>,
}

/// Files and directories to park.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct ParkRequest {
    /// Absolute paths on the server, in the inventory's roots.
    pub paths: Vec<String>,
    /// Why; replaces an earlier note.
    #[serde(default)]
    pub note: Option<String>,
    /// Remove the marks on what lies below the paths.
    #[serde(default)]
    pub clear_below: bool,
}

/// Files and directories to unpark.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct UnparkRequest {
    /// Absolute paths on the server, in the inventory's roots. They need not
    /// exist any more.
    pub paths: Vec<String>,
    /// Remove the marks on what lies below the paths.
    #[serde(default)]
    pub clear_below: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ParkChange {
    /// The paths, with symbolic links resolved.
    pub paths: Vec<String>,
    /// Number of marks below them, which still apply there.
    pub marks_below: u64,
}

/// A path that was parked, or unparked although it lies in a parked directory.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ParkMark {
    pub path: String,
    pub parked: bool,
    pub note: Option<String>,
}

/// What to scan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct ScanRequest {
    /// Read all files, not only new ones and those whose size or modification
    /// time changed.
    pub full: bool,
}

/// The running scan or, if none is, the last one since the server started.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ScanStatus {
    pub running: bool,
    /// Why the scan, or that of some root, failed. The others are scanned.
    pub failure: Option<String>,
    /// Number of audio files found so far.
    pub files: u64,
    /// How many of them have been processed.
    pub done: u64,
    /// New files, including those that were missing.
    pub added: u64,
    pub changed: u64,
    /// Known files that no longer exist.
    pub removed: u64,
    pub unchanged: u64,
    /// The files and directories that could not be read; the files include
    /// those of earlier scans.
    pub errors: Vec<ScanError>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ScanError {
    pub path: String,
    pub message: String,
}

/// How many files of a directory, including its subdirectories, carry which
/// identification. A file can carry several. IDs are checked for their form
/// only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CoverageCounts {
    pub files: u64,
    /// Parked files. The other counts leave them out.
    pub parked: u64,
    pub release_id: u64,
    pub track_id: u64,
    pub recording_id: u64,
    pub disc_id: u64,
    /// Files without any of these.
    pub unidentified: u64,
    /// Files that could not be read; they are unidentified, too.
    pub unreadable: u64,
    /// Files that belong to an accepted release. Always 0 in this version.
    pub resolved: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DirectoryCoverage {
    pub path: String,
    pub counts: CoverageCounts,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Coverage {
    /// The directory; null for the whole inventory.
    pub path: Option<String>,
    pub total: CoverageCounts,
    /// The subdirectories containing audio files; the roots for the whole
    /// inventory.
    pub children: Vec<DirectoryCoverage>,
}

/// The kind of evidence for a candidate, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum Tier {
    /// Release or track IDs.
    A,
    /// Disc IDs, confirmed by recording IDs or durations.
    B,
    /// Recording IDs.
    C,
    /// Several releases fit equally well.
    D,
}

impl Tier {
    pub const ALL: [Tier; 4] = [Tier::A, Tier::B, Tier::C, Tier::D];
}

/// Why a file is taken for a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    /// It has its track ID.
    Track,
    /// It has its recording ID.
    Recording,
    /// It is at its position on a disc with the disc ID, and as long.
    Duration,
}

/// The running match or, if none is, the last one since the server started.
/// The counts are known at its end.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MatchStatus {
    pub running: bool,
    /// Why the match failed. The candidates are those of the match before.
    pub failure: Option<String>,
    /// Files that were matched against MusicBrainz.
    pub files: u64,
    /// Those that are in a candidate.
    pub matched_files: u64,
    pub candidates: u64,
    /// Different IDs in tags that MusicBrainz does not know.
    pub unknown_ids: u64,
}

/// A set of files that make up a release. All its audio tracks have a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CandidateSummary {
    /// Valid until the next match.
    pub id: i64,
    pub tier: Tier,
    /// Of the release with the best evidence.
    pub title: String,
    pub artist: String,
    /// Number of releases that fit the files.
    pub editions: u64,
    /// Number of different albums among them.
    pub albums: u64,
    pub files: u64,
    /// Number of directories with these files.
    pub directories: u64,
    /// Files with a recording ID other than the track's.
    pub conflicts: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CandidateList {
    /// There are files that the last match has not seen as they are now, or
    /// that were parked then.
    pub outdated: bool,
    /// Candidates of these tiers with files that are parked or gone.
    pub hidden: u64,
    /// By tier, then by the number of directories.
    pub candidates: Vec<CandidateSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CandidateDetail {
    pub summary: CandidateSummary,
    /// The releases that fit the files, the best evidence first.
    pub editions: Vec<CandidateEdition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CandidateEdition {
    /// The evidence for this release, never D.
    pub tier: Tier,
    /// Release MBID.
    pub release_id: String,
    /// Release group MBID.
    pub album_id: String,
    pub title: String,
    pub artist: String,
    pub date: Option<String>,
    pub country: Option<String>,
    pub format: Option<String>,
    pub catalog_number: Option<String>,
    /// All audio tracks, in order.
    pub tracks: Vec<CandidateTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CandidateTrack {
    pub disc: i32,
    pub position: i32,
    /// Track MBID.
    pub track_id: String,
    /// Recording MBID.
    pub recording_id: String,
    pub title: String,
    pub length_ms: Option<i64>,
    /// Path of the file.
    pub file: String,
    pub file_duration_ms: Option<i64>,
    pub evidence: Evidence,
    /// The file has a recording ID, but not the track's.
    pub conflict: bool,
}
