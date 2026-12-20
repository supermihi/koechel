//! The Köchel HTTP API (decisions D27): the request and response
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
    Recording,
}

impl EntityKind {
    pub const ALL: [EntityKind; 4] = [EntityKind::Artist, EntityKind::Work, EntityKind::Album, EntityKind::Recording];

    pub fn as_str(self) -> &'static str {
        match self {
            EntityKind::Artist => "artist",
            EntityKind::Work => "work",
            EntityKind::Album => "album",
            EntityKind::Recording => "recording",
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

    /// The pill for an entity; `None` for a recording, which is no pill.
    pub fn new(kind: EntityKind, id: String) -> Option<Self> {
        match kind {
            EntityKind::Artist => Some(Pill::Artist(id)),
            EntityKind::Work => Some(Pill::Work(id)),
            EntityKind::Album => Some(Pill::Album(id)),
            EntityKind::Recording => None,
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
    /// work, album or recording) with a name containing a word that starts
    /// with it. A word of digits only must match a whole word. Suggestions
    /// complete its trailing words.
    pub text: Option<String>,
    /// The keys to group results by, outermost first, each at most once;
    /// empty for an ungrouped list. No effect on suggestions.
    pub grouping: Vec<GroupKey>,
    /// How to order the levels of the result tree, each level at most once.
    /// A level without an order has its default, ascending: composers,
    /// performers and works by name, albums by artist, recordings in track
    /// order.
    pub sort: Vec<Sort>,
}

/// A level of the result tree: the groups by a key, or the recordings
/// (with the albums that are groups where results are not grouped by
/// album).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum SortLevel {
    Album,
    Work,
    Composer,
    Performer,
    Recording,
}

impl From<GroupKey> for SortLevel {
    fn from(key: GroupKey) -> Self {
        match key {
            GroupKey::Album => SortLevel::Album,
            GroupKey::Work => SortLevel::Work,
            GroupKey::Composer => SortLevel::Composer,
            GroupKey::Performer => SortLevel::Performer,
        }
    }
}

/// What a level is ordered by. Unknown values come last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum SortField {
    /// An artist's name; a work's or recording's composers, then title; an
    /// album's title.
    Name,
    /// An album's artist credit, then year and title; elsewhere as `name`.
    Artist,
    /// Recordings within an album as its tracklist, elsewhere as `name`.
    Track,
    /// A recording's year; an album's year; a group's earliest recording.
    Year,
    /// A recording's length; a group's total length.
    Length,
    /// A group's number of recordings; recordings have none.
    Count,
}

impl SortField {
    /// The default order of a level.
    pub fn default_for(level: SortLevel) -> SortField {
        match level {
            SortLevel::Composer | SortLevel::Performer | SortLevel::Work => SortField::Name,
            SortLevel::Album => SortField::Artist,
            SortLevel::Recording => SortField::Track,
        }
    }
}

/// The order of one level. In any order, indirect results come after
/// direct ones; ties keep the default order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Sort {
    pub level: SortLevel,
    pub by: SortField,
    #[serde(default)]
    pub descending: bool,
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
    /// An individual performer of a recording without a main conductor or
    /// ensemble, or a performer named in the artist credit without a more
    /// specific role (a band, a leader).
    Performer,
    /// A performer of a track who is neither in its artist credit nor a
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
    /// The instruments and voices they are credited with in this role, as
    /// MusicBrainz names them ("piano", "soprano vocals"), each once.
    pub instruments: Vec<String>,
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

/// What the results hold, each counted once however often it is listed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Counts {
    /// The albums that are groups.
    pub albums: u32,
    pub recordings: u32,
    /// The root works of the recordings.
    pub works: u32,
    /// The composers of the recordings.
    pub composers: u32,
    /// The main performers of the recordings.
    pub performers: u32,
    /// The indirect albums, and the recordings that are indirect where they
    /// are listed.
    pub indirect: u32,
}

impl Results {
    /// The rows of all results in display order, regardless of grouping; a
    /// result in several groups is repeated.
    pub fn rows(&self) -> Vec<&RecordingRow> {
        fn collect<'a>(nodes: &'a [Node], out: &mut Vec<&'a RecordingRow>) {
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
/// group it belongs to. An album is always a group, of its matching
/// recordings, also where results are not grouped by album.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Group {
    /// The key it was grouped by. Results without that key are the nodes of
    /// the level that are not groups by it.
    pub by: GroupKey,
    /// The entities it is a group of: one, or for a group by composer or
    /// performer several artists with the same recordings.
    pub keys: Vec<Entity>,
    /// Whether the key is an album that is not a result itself and only
    /// contains results. Does not depend on the enclosing groups.
    pub indirect: bool,
    /// The number of distinct matching recordings in this group. For an
    /// album, "contains `matches` of `recordings`".
    pub matches: u32,
    /// The total length of those recordings, as far as they have one.
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
    /// Empty for an album that matches although none of its recordings
    /// does.
    #[cfg_attr(feature = "openapi", schema(no_recursion))]
    pub nodes: Vec<Node>,
}

/// A recording.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ResultNode {
    pub row: RecordingRow,
    /// The albums that the recording matches some word by only because of
    /// their titles, except an enclosing album group; empty for a direct
    /// result.
    pub via: Vec<AlbumRef>,
}

/// A work by id, with its display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WorkRef {
    pub id: String,
    pub title: String,
}

/// An album by id, with its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AlbumRef {
    pub id: String,
    pub title: String,
    /// The id of its front cover, if it has one.
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub cover: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RecordingRow {
    pub id: String,
    /// The work's display name; the first track's name if it has no work.
    pub work: String,
    /// The work's id; null if it has no work.
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub work_id: Option<String>,
    /// The MusicBrainz id of its recording, if it has a single track.
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub mb_recording_id: Option<String>,
    /// The work's `composer_first`; false if it has no work.
    pub composer_first: bool,
    /// Everyone the recording credits, composers included, in display
    /// order: show them as they come. The client chooses whom to show.
    pub credits: Vec<Credit>,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub year: Option<i32>,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
    /// The albums the recording is owned on, earliest first.
    pub owned_on: Vec<AlbumRef>,
    /// How many tracks its track list shows: 0 if it is a single track
    /// that is all of its work (a song), which the row already names.
    pub tracks: u32,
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
    /// How many recordings the album contains.
    pub recordings: u32,
    /// The total length of its recordings, as far as they have one.
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
    /// The id of its front cover, if it has one.
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub cover: Option<i64>,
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
    /// Whether the work is known by its composer, as classical works are:
    /// show "Composer: title" if so, and "title – composer" if not.
    pub composer_first: bool,
}

/// The kind of an artist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum ArtistKind {
    Person,
    Group,
    Orchestra,
    Choir,
    Other,
}

/// In how many recordings an artist has a role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RoleCount {
    pub role: Role,
    pub recordings: u32,
    /// The distinct root works of those recordings.
    pub works: u32,
    /// The total length of those recordings, as far as they have one.
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
}

/// An artist: what Köchel knows about them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ArtistDetail {
    pub id: String,
    /// The display name.
    pub name: String,
    pub kind: ArtistKind,
    /// Other names the artist is found by, sorted.
    pub names: Vec<String>,
    /// The roles the artist has on recordings, with the number of recordings
    /// for each, the most frequent first.
    pub roles: Vec<RoleCount>,
    /// How many albums have the artist in their artist credit.
    pub albums: u32,
}

/// A work: what Köchel knows about it. Any work in the collection's data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WorkDetail {
    pub id: String,
    /// The display name.
    pub name: String,
    pub composers: Vec<ArtistRef>,
    /// Whether the work is known by its composer, as classical works are.
    pub composer_first: bool,
    /// Other names the work is found by, sorted.
    pub names: Vec<String>,
    /// Its ancestors in the work hierarchy, the root first.
    pub parents: Vec<WorkRef>,
    /// Its direct parts, sorted by name.
    pub parts: Vec<WorkRef>,
    /// How many recordings of the collection are of the work or of one of
    /// its parts.
    pub recordings: u32,
    /// The total length of those recordings, as far as they have one.
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
}

/// A recording: its summary and its tracks, once each, however many copies
/// are owned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RecordingDetail {
    pub summary: RecordingRow,
    pub tracks: Vec<RecordingTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RecordingTrack {
    /// The track's MusicBrainz recording.
    pub mb_recording_id: String,
    /// The works it is a performance of.
    pub works: Vec<WorkRef>,
    /// Its work's name relative to the recording's work ("I. Allegro ma
    /// non tanto"); the track name if it has no work.
    pub title: String,
    #[cfg_attr(feature = "openapi", schema(required = true))]
    pub length_ms: Option<i64>,
}

/// An album: its summary and its recordings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AlbumDetail {
    pub summary: AlbumRow,
    /// In the order of the tracklist of its earliest owned product, then
    /// those only on other products.
    pub recordings: Vec<RecordingRow>,
}

impl RecordingRow {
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

    /// The instruments an artist is credited with in any of `roles`, each
    /// once, in credit order.
    pub fn instruments(&self, artist: &ArtistRef, roles: &[Role]) -> Vec<&str> {
        let mut out: Vec<&str> = vec![];
        for c in self.credits.iter().filter(|c| c.artist.id == artist.id && roles.contains(&c.role)) {
            for i in &c.instruments {
                if !out.contains(&i.as_str()) {
                    out.push(i);
                }
            }
        }
        out
    }
}

/// Which directories the inventory covers, as absolute paths on the server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct InventorySettings {
    /// The directories to scan, by name.
    pub roots: Vec<Root>,
}

/// A directory of audio files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct Root {
    /// Identifies the root; it does not change. Not empty, without `/`.
    pub name: String,
    /// Absolute. When setting it, `~` at the start stands for the server's
    /// home directory.
    pub path: String,
}

/// New inventory settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct InventorySettingsChange {
    /// The directories to scan, by name. They must not contain each other. A
    /// root of the same name with another path is moved there.
    pub roots: Vec<Root>,
    /// Remove roots even if parks lie in them, dropping those.
    #[serde(default)]
    pub force: bool,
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
    /// Unpark what is parked below the paths.
    #[serde(default)]
    pub clear_below: bool,
}

/// Files and directories to unpark.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct UnparkRequest {
    /// Absolute paths on the server, in the inventory's roots, not in a
    /// parked directory. They need not exist any more.
    pub paths: Vec<String>,
    /// Unpark what is parked below the paths.
    #[serde(default)]
    pub clear_below: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ParkChange {
    /// The paths, with symbolic links resolved.
    pub paths: Vec<String>,
    /// Number of parks below them, which still apply there.
    pub marks_below: u64,
}

/// A parked file or directory, with everything in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ParkMark {
    pub path: String,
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
    pub mb_track_id: u64,
    pub mb_recording_id: u64,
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

/// How strongly a candidate's files point to a release, the strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Strength {
    /// One release fits all files completely, and the evidence points to it
    /// rather than to any other.
    Unique,
    /// Several releases fit the files completely and equally well.
    Ambiguous,
}

impl Strength {
    pub const ALL: [Strength; 2] = [Strength::Unique, Strength::Ambiguous];

    pub fn name(self) -> &'static str {
        match self {
            Strength::Unique => "unique",
            Strength::Ambiguous => "ambiguous",
        }
    }

    pub fn parse(s: &str) -> Option<Strength> {
        Strength::ALL.into_iter().find(|x| x.name().eq_ignore_ascii_case(s.trim()))
    }
}

/// A way the files point to a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Ground {
    /// Files carry the release's MBID.
    ReleaseId,
    /// Files carry MB track IDs of the release.
    MbTrackIds,
    /// Every medium has a disc with its disc ID and number of MB tracks.
    DiscIds,
    /// Files carry the MB recording IDs of all its MB tracks.
    MbRecordingIds,
    /// A directory holds all its MB tracks and nothing else.
    OwnDirectory,
}

impl Ground {
    pub const ALL: [Ground; 5] =
        [Ground::ReleaseId, Ground::MbTrackIds, Ground::DiscIds, Ground::MbRecordingIds, Ground::OwnDirectory];

    pub fn name(self) -> &'static str {
        match self {
            Ground::ReleaseId => "release_id",
            Ground::MbTrackIds => "mb_track_ids",
            Ground::DiscIds => "disc_ids",
            Ground::MbRecordingIds => "mb_recording_ids",
            Ground::OwnDirectory => "own_directory",
        }
    }
}

/// Why a file is taken for an MB track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    /// It has its MB track ID.
    MbTrack,
    /// It has its MB recording ID.
    MbRecording,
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

/// A set of files that make up a release. All its audio MB tracks have a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CandidateSummary {
    /// Valid until the next match.
    pub id: i64,
    pub strength: Strength,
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
    /// Files with an MB recording ID other than the MB track's.
    pub conflicts: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CandidateList {
    /// There are files that the last match has not seen as they are now, or
    /// that were parked then.
    pub outdated: bool,
    /// Candidates of these strengths with files that are parked or gone.
    pub hidden: u64,
    /// All candidates asked for, of which `candidates` is the page.
    pub total: u64,
    /// The strongest evidence first, then the fewest directories.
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
    /// All the ways the files point to this release, strongest first.
    pub grounds: Vec<Ground>,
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
    /// All audio MB tracks, in order.
    pub mb_tracks: Vec<CandidateMbTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CandidateMbTrack {
    pub disc: i32,
    pub position: i32,
    pub mb_track_id: String,
    pub mb_recording_id: String,
    pub title: String,
    pub length_ms: Option<i64>,
    /// Path of the file.
    pub file: String,
    pub file_duration_ms: Option<i64>,
    pub evidence: Evidence,
    /// The file has an MB recording ID, but not the MB track's.
    pub conflict: bool,
}

/// Files, with their total length and size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Amount {
    pub files: u64,
    /// Total duration; files of unknown duration count 0.
    pub duration_ms: u64,
    pub bytes: u64,
}

impl Amount {
    pub fn add(&mut self, other: Amount) {
        self.files += other.files;
        self.duration_ms += other.duration_ms;
        self.bytes += other.bytes;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct StrengthAmount {
    pub strength: Strength,
    pub amount: Amount,
}

/// Where the files of a directory, including its subdirectories, stand in
/// ingestion. Every file counts in exactly one of the parts, so they add up
/// to `all`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProgressCounts {
    pub all: Amount,
    /// Files of an identified release that is not added.
    pub identified: Amount,
    /// Files of an added release.
    pub added: Amount,
    /// Files in a candidate of the last match, by the strongest of their
    /// candidates; every strength is listed.
    pub candidates: Vec<StrengthAmount>,
    /// Readable, unparked files of no release and in no candidate.
    pub unproposed: Amount,
    pub parked: Amount,
    /// Unparked files that could not be read.
    pub unreadable: Amount,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DirectoryProgress {
    pub path: String,
    pub counts: ProgressCounts,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Progress {
    /// The directory; null for the whole inventory.
    pub path: Option<String>,
    /// The last match has not seen all files as they are now.
    pub outdated: bool,
    pub total: ProgressCounts,
    /// The subdirectories containing audio files; the roots for the whole
    /// inventory.
    pub children: Vec<DirectoryProgress>,
}

/// Which release of a candidate its files are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct IdentifyRequest {
    /// Release MBID: one of the candidate's editions.
    pub release_id: String,
}

/// How far a release of the collection is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum ReleaseState {
    /// Its files are linked to its MB tracks; it is not in the music
    /// database.
    Identified,
    /// It belongs in the music database.
    Added,
}

/// A release of the collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CollectionRelease {
    /// Release MBID.
    pub release_id: String,
    /// As MusicBrainz has them; unknown until the next match if the release
    /// was not identified here.
    pub title: Option<String>,
    pub artist: Option<String>,
    pub state: ReleaseState,
    /// It is in the music database, so the search finds it.
    pub searchable: bool,
    /// Number of its MB tracks that have a file.
    pub files: u64,
}

/// Releases to add to the music database.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct AddRequest {
    /// Release MBIDs of the collection.
    pub release_ids: Vec<String>,
}

/// What adding to the music database is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum AddPhase {
    /// Reading the added releases from MusicBrainz.
    Reading,
    /// Rebuilding the music database.
    Projecting,
    /// Downloading the cover images that are missing; the releases are searchable.
    Covers,
}

/// The running addition to the music database or, if none runs, the last one
/// since the server started.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AddStatus {
    pub running: bool,
    pub phase: Option<AddPhase>,
    /// Why it failed; the releases stay added, and the next addition takes them.
    pub failure: Option<String>,
    /// Cover images downloaded, and not downloadable.
    pub covers_new: u64,
    pub covers_failed: u64,
    /// The music database it built; null until it is built, or if that failed.
    pub projected: Option<ProjectStatus>,
}

/// What updating the files is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum UpdatePhase {
    Scanning,
    Matching,
}

/// The running update of the files or, if none runs, the last one since the
/// server started.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UpdateStatus {
    pub running: bool,
    pub phase: Option<UpdatePhase>,
    /// The scan of this update.
    pub scan: ScanStatus,
    /// Its match; null without a MusicBrainz database, or before it starts.
    #[serde(rename = "match")]
    pub matching: Option<MatchStatus>,
    /// The server can match: it has a MusicBrainz database.
    pub can_match: bool,
}

/// What the music database was rebuilt from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProjectStatus {
    /// Releases in the music database.
    pub releases: u64,
    pub albums: u64,
    pub recordings: u64,
}

/// What a rebuild of the music database did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProjectOutcome {
    /// The music database it built.
    pub projected: ProjectStatus,
    /// Null if the built database replaced the music database. Otherwise
    /// MusicBrainz had changed: the rebuild was a sync that changes the
    /// collection, pending until accepted, and these are its changes.
    pub pending: Option<PendingSync>,
}

/// Whether MusicBrainz has changed since the music database was built, and
/// the sync that takes the changes in.
///
/// A sync builds a new music database and compares it with the one in use.
/// If the collection is unchanged, the new one replaces it at once; otherwise
/// it is pending until accepted. Searches use the old one until then.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SyncStatus {
    /// The replication sequence of the MusicBrainz state the music database
    /// was built from; null if unknown.
    pub home: Option<i32>,
    /// The current replication sequence of MusicBrainz; null if unknown, or
    /// the server has no MusicBrainz database.
    pub mirror: Option<i32>,
    /// MusicBrainz has changed since the music database was built; adding is
    /// refused until a sync is in use. Never true for a music database without
    /// releases.
    pub behind: bool,
    pub running: bool,
    /// Why the last sync failed.
    pub failure: Option<String>,
    /// The music database of the last sync, which changes the collection and
    /// is not in use until accepted.
    pub pending: Option<PendingSync>,
}

/// A sync whose music database changes the collection.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PendingSync {
    /// The replication sequence of the music database in use.
    pub from: Option<i32>,
    /// The replication sequence it was built from.
    pub to: Option<i32>,
    pub projected: ProjectStatus,
    /// The tables of the music database that differ, by rows.
    pub changes: Vec<TableChanges>,
}

/// How the rows of a table of the music database differ in a sync.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TableChanges {
    /// The table, as named in the music database's schema (`artist`,
    /// `recording`, `credit`, …).
    pub table: String,
    /// Rows by key: only in the new database, only in the old one, and in both
    /// but different. A row's key is its table's primary key, or the whole
    /// row if there is none.
    pub added: u64,
    pub removed: u64,
    pub changed: u64,
}
