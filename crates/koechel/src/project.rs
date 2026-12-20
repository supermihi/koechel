//! Ingestion stage 2: project a [`Snapshot`] into Köchel's own model,
//! stored in SQLite. Deterministic: same snapshot + settings ⇒ same database.
//!
//! Layers (see `schema.sql` and docs/reference/data-model.md):
//! - source: artists, works, albums/releases/positions, tracks, close to MB
//! - derived: work closure, recordings, credits
//! - query bridge: `path`, which term entities lead to which result

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{Connection, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::mb::{self, SPECIAL_ARTISTS};
use crate::snapshot::{KINDS, Manifest, Snapshot};

/// Projection parameters that are user preferences rather than data.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Ranked alias locales for names, e.g. `["de", "en"]`.
    #[serde(default)]
    pub languages: Vec<String>,
}

#[derive(Debug)]
pub struct Stats {
    pub owned_releases: usize,
    pub snapshot_entities: usize,
    pub recordings: usize,
    pub albums: usize,
}

pub use koechel_api::Role;

/// Lowercases and folds the letters that FTS5's `remove_diacritics` cannot
/// (they have no Unicode decomposition). Applied identically to indexed names
/// and typed text (D8).
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'ł' => out.push('l'),
            'ß' => out.push_str("ss"),
            'ø' => out.push('o'),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            'đ' | 'ð' => out.push('d'),
            'þ' => out.push_str("th"),
            'ı' => out.push('i'),
            c => out.push(c),
        }
    }
    out
}

/// The words of typed text (D15): maximal runs of
/// alphanumeric characters, as `(byte offset in text, folded word)`.
pub fn words(text: &str) -> Vec<(usize, String)> {
    let mut out = vec![];
    let mut start = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, fold(&text[s..i])));
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// FTS5 query matching names in which every one of `words` (folded, see
/// [`words`]) starts a word, in any order. A word of digits only must be a
/// whole word (`3` matches "No. 3", not "Op. 30").
pub fn fts_query<S: AsRef<str>>(words: &[S]) -> String {
    words
        .iter()
        .map(|w| {
            let w = w.as_ref();
            if w.chars().all(|c| c.is_ascii_digit()) { format!("\"{w}\"") } else { format!("\"{w}\"*") }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn project(snapshot: &Snapshot, settings: &Settings, db_path: &Path) -> Result<Stats> {
    let manifest = snapshot.manifest()?;
    let mut snapshot_entities = 0;
    for kind in KINDS {
        snapshot_entities += snapshot.entities(kind)?.len();
    }
    let mut src = Source::load(snapshot)?;
    // The snapshot may hold releases that are no longer owned (they are
    // fetched only once); the manifest says which are.
    src.releases.retain(|id, _| manifest.owned_releases.contains(id));
    let (recordings, albums) = write(&src, &manifest, settings, db_path)?;
    Ok(Stats { owned_releases: manifest.owned_releases.len(), snapshot_entities, recordings, albums })
}

/// Write the database of an empty collection to `db_path`.
pub fn empty(db_path: &Path) -> Result<()> {
    let src = Source { artists: BTreeMap::new(), works: BTreeMap::new(), tracks: BTreeMap::new(), releases: BTreeMap::new() };
    let manifest = Manifest { owned_releases: vec![], mb_replication_sequence: None, counts: BTreeMap::new() };
    write(&src, &manifest, &Settings::default(), db_path).map(|_| ())
}

/// Replace `db_path` with the projection of `src`; returns the number of
/// recordings and albums.
fn write(src: &Source, manifest: &Manifest, settings: &Settings, db_path: &Path) -> Result<(usize, usize)> {
    if db_path.exists() {
        fs::remove_file(db_path).with_context(|| format!("removing {}", db_path.display()))?;
    }
    if let Some(dir) = db_path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut conn = Connection::open(db_path)?;
    conn.execute_batch(include_str!("schema.sql"))?;
    let tx = conn.transaction()?;
    {
        let mut put = tx.prepare("INSERT INTO meta (key, value) VALUES (?1, ?2)")?;
        put.execute(("schema", "iteration-1.2"))?;
        put.execute(("settings", serde_json::to_string(settings)?))?;
        put.execute(("snapshot_manifest", serde_json::to_string(&manifest)?))?;
    }
    let counts = Projection::new(src, settings).write(&tx)?;
    tx.commit()?;
    Ok(counts)
}

/// The snapshot, parsed.
struct Source {
    artists: BTreeMap<String, mb::Artist>,
    works: BTreeMap<String, mb::Work>,
    tracks: BTreeMap<String, mb::MbRecording>,
    releases: BTreeMap<String, mb::Release>,
}

impl Source {
    fn load(snapshot: &Snapshot) -> Result<Self> {
        fn load<T: serde::de::DeserializeOwned>(s: &Snapshot, kind: &str) -> Result<BTreeMap<String, T>> {
            s.entities(kind)?.into_iter().map(|(id, v)| Ok((id.clone(), mb::parse(&id, v)?))).collect()
        }
        Ok(Self {
            artists: load(snapshot, "artist")?,
            works: load(snapshot, "work")?,
            tracks: load(snapshot, "recording")?,
            releases: load(snapshot, "release")?,
        })
    }
}

/// How a track-level performer relationship contributes, before the
/// recording context decides soloist vs. performer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PerformerKind {
    Conductor,
    Ensemble,
    Individual,
}

#[derive(Debug, Clone, Copy)]
enum PartKind {
    Movement,
    Collection,
    Plain,
}

impl PartKind {
    fn as_str(self) -> &'static str {
        match self {
            PartKind::Movement => "movement",
            PartKind::Collection => "collection",
            PartKind::Plain => "plain",
        }
    }
}

/// A performer's standing on a track (D32).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// In the artist credit, or every performer if the credit names none.
    Main,
    /// A member of a group in the artist credit: no credit of their own.
    Folded,
    /// Anyone else: a guest, session player or sideman.
    Side,
}

/// A track-level performer relationship.
struct Performer {
    artist: String,
    kind: PerformerKind,
    /// Its instruments and voices, as MB names them.
    instruments: Vec<String>,
    standing: Standing,
}

/// Main and side performers (D32): the track's artist credit decides.
/// A performer named in `credited` is main; one who is a member of a group
/// named there is folded into it; anyone else is a side performer. If the
/// credit names none of the performers, directly or by membership (e.g. only
/// the composer is credited), all performers are main.
fn standings(performers: &[(&str, &mb::Artist)], credited: &[String]) -> Vec<Standing> {
    let standings: Vec<Standing> = performers
        .iter()
        .map(|(id, artist)| {
            if credited.iter().any(|c| c == id) {
                Standing::Main
            } else if artist.groups().any(|g| credited.iter().any(|c| c == g)) {
                Standing::Folded
            } else {
                Standing::Side
            }
        })
        .collect();
    if standings.iter().all(|s| *s == Standing::Side) {
        vec![Standing::Main; standings.len()]
    } else {
        standings
    }
}

/// The artists of a recording's artist credits who perform without a main
/// performing relationship of their own (a band whose members are folded, a
/// leader), and so are credited as `performer`: all of them but those who
/// only wrote the work, unless that leaves the recording without main
/// performers (a singer-songwriter). `performs` are the main performers by
/// relationship, `writers` the composers and lyricists of its works.
fn performers_by_credit<'s>(credited: &[&'s str], performs: &BTreeSet<&str>, writers: &BTreeSet<&str>) -> BTreeSet<&'s str> {
    let without: Vec<&str> = credited.iter().copied().filter(|a| !performs.contains(a)).collect();
    let performing: BTreeSet<&str> = without.iter().copied().filter(|a| !writers.contains(a)).collect();
    if performing.is_empty() && performs.is_empty() { without.into_iter().collect() } else { performing }
}

/// Whether a recording makes its work composer-first (D46): an owned MB
/// track of it is credited to one of its `composers`, and none of them
/// performs on it, as one of its main performers `performs` or as a member
/// of one.
fn credits_composer(composers: &[(&str, &mb::Artist)], credited: &BTreeSet<&str>, performs: &BTreeSet<&str>) -> bool {
    composers.iter().any(|(id, _)| credited.contains(id))
        && !composers.iter().any(|(id, a)| performs.contains(id) || a.groups().any(|g| performs.contains(g)))
}

/// What a track contributes to recording detection and credits.
struct TrackFacts {
    works: Vec<String>,
    /// The root work, if the track's works have exactly one.
    root: Option<String>,
    year: Option<i32>,
    /// The artists of its artist credit, in credit order (known artists only).
    credited: Vec<String>,
    performers: Vec<Performer>,
    /// Conductor and ensemble artists, or, if there are none, the individual
    /// performers: a change of them splits a run.
    key_performers: BTreeSet<String>,
}

struct Projection<'a> {
    src: &'a Source,
    languages: &'a [String],
    /// (parent, child) → kind, both works in the snapshot.
    parts: BTreeMap<(String, String), PartKind>,
    /// work → its ancestors-or-self with depth (all `parts` links).
    ancestors: BTreeMap<String, BTreeMap<String, i32>>,
    /// work → own and inherited composer/lyricist credits.
    work_credits: BTreeMap<String, BTreeSet<(String, Role)>>,
    tracks: BTreeMap<String, TrackFacts>,
}

impl<'a> Projection<'a> {
    fn new(src: &'a Source, settings: &'a Settings) -> Self {
        let mut p = Projection {
            src,
            languages: &settings.languages,
            parts: BTreeMap::new(),
            ancestors: BTreeMap::new(),
            work_credits: BTreeMap::new(),
            tracks: BTreeMap::new(),
        };
        p.derive_works();
        p.derive_tracks();
        p
    }

    fn derive_works(&mut self) {
        let works = &self.src.works;
        for w in works.values() {
            for r in &w.relationships {
                if r.kind != "parts" || r.target_type != "work" || !works.contains_key(&r.target) {
                    continue;
                }
                let edge = if r.direction.as_deref() == Some("backward") {
                    (r.target.clone(), w.mbid.clone())
                } else {
                    (w.mbid.clone(), r.target.clone())
                };
                let kind = if r.has_attr("part of collection") {
                    PartKind::Collection
                } else if r.has_attr("movement") {
                    PartKind::Movement
                } else {
                    PartKind::Plain
                };
                self.parts.insert(edge, kind);
            }
        }
        let mut parents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (parent, child) in self.parts.keys() {
            parents.entry(child.as_str()).or_default().push(parent.as_str());
        }
        for id in works.keys() {
            // Breadth-first, so each ancestor gets its minimal depth.
            let mut seen = BTreeMap::from([(id.clone(), 0)]);
            let mut frontier = vec![id.as_str()];
            let mut depth = 0;
            while !frontier.is_empty() {
                depth += 1;
                let mut next = vec![];
                for w in frontier {
                    for &p in parents.get(w).into_iter().flatten() {
                        if !seen.contains_key(p) {
                            seen.insert(p.to_string(), depth);
                            next.push(p);
                        }
                    }
                }
                frontier = next;
            }
            self.ancestors.insert(id.clone(), seen);
        }
        for id in works.keys() {
            let mut credits = BTreeSet::new();
            for anc in self.ancestors[id].keys() {
                for r in &works[anc].relationships {
                    if r.target_type != "artist" || !self.src.artists.contains_key(&r.target) {
                        continue;
                    }
                    let role = match r.kind.as_str() {
                        "composer" | "writer" => Role::Composer,
                        "lyricist" | "librettist" => Role::Lyricist,
                        _ => continue,
                    };
                    credits.insert((r.target.clone(), role));
                }
            }
            self.work_credits.insert(id.clone(), credits);
        }
    }

    /// The root work: climb `parts` links, except collection membership (D12).
    fn root(&self, work: &str) -> String {
        let mut current = work.to_string();
        let mut visited = BTreeSet::new();
        while visited.insert(current.clone()) {
            match parent(&self.parts, &current) {
                Some(p) => current = p.to_string(),
                None => break,
            }
        }
        current
    }

    fn derive_tracks(&mut self) {
        const PERFORMING_RELS: [&str; 6] =
            ["performance", "instrument", "vocal", "performer", "conductor", "performing orchestra"];
        const FLAGS: [&str; 4] = ["guest", "solo", "additional", "minor"];
        let mut tracks = BTreeMap::new();
        for r in self.src.tracks.values() {
            let mut works = vec![];
            let mut performers = vec![];
            let mut year: Option<i32> = None;
            for rel in &r.relationships {
                if PERFORMING_RELS.contains(&rel.kind.as_str())
                    && let Some(y) = rel.begin.as_deref().and_then(mb::year)
                {
                    year = Some(year.map_or(y, |old| old.min(y)));
                }
                if rel.kind == "performance" && rel.target_type == "work" {
                    if self.src.works.contains_key(&rel.target) && !works.contains(&rel.target) {
                        works.push(rel.target.clone());
                    }
                    continue;
                }
                if rel.target_type != "artist" {
                    continue;
                }
                let Some(artist) = self.src.artists.get(&rel.target) else { continue };
                let collective = matches!(artist.kind.as_deref(), Some("Group" | "Orchestra" | "Choir"));
                let kind = match rel.kind.as_str() {
                    "conductor" => PerformerKind::Conductor,
                    "performing orchestra" => PerformerKind::Ensemble,
                    "instrument" | "vocal" | "performer" if collective => PerformerKind::Ensemble,
                    "instrument" | "vocal" | "performer" => PerformerKind::Individual,
                    _ => continue,
                };
                let instruments: Vec<String> = rel
                    .attributes
                    .iter()
                    .map(|a| a.name.as_str())
                    .filter(|a| !FLAGS.contains(a))
                    .map(String::from)
                    .collect();
                performers.push((rel.target.as_str(), artist, kind, instruments));
            }
            let roots: BTreeSet<String> = works.iter().map(|w| self.root(w)).collect();
            let root = (roots.len() == 1).then(|| roots.into_iter().next().unwrap());
            let collective: BTreeSet<String> = performers
                .iter()
                .filter(|(_, _, k, _)| *k != PerformerKind::Individual)
                .map(|(a, ..)| a.to_string())
                .collect();
            let key_performers = if collective.is_empty() {
                performers.iter().map(|(a, ..)| a.to_string()).collect()
            } else {
                collective
            };
            let mut credited: Vec<String> = vec![];
            for c in &r.artist_credit {
                if self.src.artists.contains_key(&c.artist)
                    && !SPECIAL_ARTISTS.contains(&c.artist.as_str())
                    && !credited.contains(&c.artist)
                {
                    credited.push(c.artist.clone());
                }
            }
            let artists: Vec<(&str, &mb::Artist)> = performers.iter().map(|(id, a, ..)| (*id, *a)).collect();
            let performers = standings(&artists, &credited)
                .into_iter()
                .zip(performers)
                .map(|(standing, (id, _, kind, instruments))| Performer {
                    artist: id.to_string(),
                    kind,
                    instruments,
                    standing,
                })
                .collect();
            tracks.insert(r.mbid.clone(), TrackFacts { works, root, year, credited, performers, key_performers });
        }
        self.tracks = tracks;
    }

    /// A recording's credits, in the display order (D32; see *Credits* in
    /// docs/reference/data-model.md). Artists of the artist credit come in
    /// its order, with their relationship roles or as performers by credit
    /// ([`performers_by_credit`]); main performers outside the credit (the
    /// fallback of [`standings`]) come by role.
    fn recording_credits<'s>(&'s self, tracks: &'s [String]) -> Vec<(&'s str, Role, &'s [String])> {
        let tracks: Vec<&TrackFacts> = tracks.iter().map(|r| &self.tracks[r]).collect();
        let main = |r: &'s TrackFacts| r.performers.iter().filter(|p| p.standing == Standing::Main);
        let has_ensemble = tracks.iter().any(|r| main(r).any(|p| p.kind != PerformerKind::Individual));
        let role = |p: &Performer| match p.kind {
            PerformerKind::Conductor => Role::Conductor,
            PerformerKind::Ensemble => Role::Ensemble,
            PerformerKind::Individual if has_ensemble => Role::Soloist,
            PerformerKind::Individual => Role::Performer,
        };
        let credited: Vec<&str> = tracks.iter().flat_map(|r| r.credited.iter().map(String::as_str)).collect();
        let performs: BTreeSet<&str> = tracks.iter().flat_map(|r| main(r).map(|p| p.artist.as_str())).collect();
        let writers: BTreeSet<&str> =
            tracks.iter().flat_map(|r| &r.works).flat_map(|w| self.work_credits[w].iter().map(|(a, _)| a.as_str())).collect();
        let mut by_credit = performers_by_credit(&credited, &performs, &writers);
        let mut out: Vec<(&str, Role, &[String])> = vec![];
        for r in &tracks {
            for a in &r.credited {
                if by_credit.remove(a.as_str()) {
                    out.push((a, Role::Performer, &[]));
                }
                for p in main(r).filter(|p| p.artist == *a) {
                    out.push((a, role(p), &p.instruments));
                }
            }
        }
        for wanted in Role::PERFORMING {
            for r in &tracks {
                for p in main(r).filter(|p| role(p) == wanted && !r.credited.contains(&p.artist)) {
                    out.push((&p.artist, wanted, &p.instruments));
                }
            }
        }
        let main_artists: BTreeSet<&str> = out.iter().map(|(a, ..)| *a).collect();
        for r in &tracks {
            for p in r.performers.iter().filter(|p| p.standing == Standing::Side) {
                if !main_artists.contains(p.artist.as_str()) {
                    out.push((&p.artist, Role::Side, &p.instruments));
                }
            }
        }
        for r in &tracks {
            for w in &r.works {
                for (a, role) in &self.work_credits[w] {
                    out.push((a, *role, &[]));
                }
            }
        }
        out
    }

    fn display_name(&self, name: &str, aliases: &[mb::Alias]) -> String {
        for lang in self.languages {
            if let Some(a) = aliases.iter().find(|a| a.primary && a.locale.as_deref() == Some(lang)) {
                return a.name.clone();
            }
        }
        name.to_string()
    }

    fn localized<'b>(&self, aliases: &'b [mb::Alias]) -> impl Iterator<Item = &'b str> {
        aliases
            .iter()
            .filter(|a| a.locale.as_ref().is_some_and(|l| self.languages.contains(l)))
            .map(|a| a.name.as_str())
    }

    /// Group owned tracks into recordings (D12). Returns the
    /// recordings as ordered track lists, sorted by id.
    fn detect_recordings(&self) -> BTreeMap<String, Vec<String>> {
        let mut uf = UnionFind::default();
        let mut first_seen: HashMap<String, usize> = HashMap::new();
        for release in self.src.releases.values() {
            let mut run: Vec<&str> = vec![];
            let mut run_leaves: BTreeSet<&str> = BTreeSet::new();
            for t in tracks_in_order(release) {
                let id = t.recording.as_str();
                let Some(rec) = self.tracks.get(id) else { continue };
                let n = first_seen.len();
                first_seen.entry(id.to_string()).or_insert(n);
                uf.add(id);
                // A work repeated from the previous track is one movement
                // split over tracks; repeated from further back, it starts a
                // new recording.
                let continues = run.last().is_some_and(|&last| {
                    let prev = &self.tracks[last];
                    rec.root.is_some()
                        && rec.root == prev.root
                        && rec.key_performers == prev.key_performers
                        && rec.works.iter().all(|w| prev.works.contains(w) || !run_leaves.contains(w.as_str()))
                });
                if !continues {
                    run.clear();
                    run_leaves.clear();
                }
                if let Some(&first) = run.first() {
                    uf.union(first, id);
                }
                run.push(id);
                run_leaves.extend(rec.works.iter().map(String::as_str));
            }
        }
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for id in first_seen.keys() {
            groups.entry(uf.find(id)).or_default().push(id.clone());
        }
        groups
            .into_values()
            .map(|mut tracks| {
                tracks.sort_by_key(|r| first_seen[r]);
                let mut sorted = tracks.clone();
                sorted.sort();
                (format!("p{:016x}", fnv1a(sorted.join(",").as_bytes())), tracks)
            })
            .collect()
    }

    fn write(&self, tx: &Transaction) -> Result<(usize, usize)> {
        let src = self.src;
        let mut names: BTreeSet<(&str, String, String)> = BTreeSet::new();
        let known_artist = |id: &str| src.artists.contains_key(id) && !SPECIAL_ARTISTS.contains(&id);

        // --- artists, works
        {
            let mut ins = tx.prepare("INSERT INTO artist (id, kind, display_name) VALUES (?1, ?2, ?3)")?;
            for a in src.artists.values() {
                let kind = match a.kind.as_deref() {
                    Some("Person") => "person",
                    Some("Group") => "group",
                    Some("Orchestra") => "orchestra",
                    Some("Choir") => "choir",
                    _ => "other",
                };
                ins.execute((&a.mbid, kind, self.display_name(&a.name, &a.aliases)))?;
                names.insert(("artist", a.mbid.clone(), a.name.clone()));
                for n in self.localized(&a.aliases) {
                    names.insert(("artist", a.mbid.clone(), n.to_string()));
                }
            }
            let mut ins = tx.prepare("INSERT INTO work (id, display_name) VALUES (?1, ?2)")?;
            for w in src.works.values() {
                ins.execute((&w.mbid, self.display_name(&w.name, &w.aliases)))?;
                names.insert(("work", w.mbid.clone(), w.name.clone()));
                for n in self.localized(&w.aliases) {
                    names.insert(("work", w.mbid.clone(), n.to_string()));
                }
                for r in &w.relationships {
                    if let Some(c) = &r.target_credit
                        && r.target_type == "artist"
                    {
                        names.insert(("artist", r.target.clone(), c.clone()));
                    }
                }
            }
            let mut ins = tx.prepare("INSERT INTO work_part (parent, child, kind) VALUES (?1, ?2, ?3)")?;
            for ((p, c), k) in &self.parts {
                ins.execute((p, c, k.as_str()))?;
            }
            let mut ins = tx.prepare(
                "INSERT INTO work_closure (ancestor, descendant, depth, relative_name) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (w, ancs) in &self.ancestors {
                let work = &src.works[w];
                let display = self.display_name(&work.name, &work.aliases);
                for (a, d) in ancs {
                    let relative = (a != w).then(|| {
                        let anc = &src.works[a];
                        let mut names = vec![self.display_name(&anc.name, &anc.aliases), anc.name.clone()];
                        names.extend(self.localized(&anc.aliases).map(String::from));
                        relative_name(&display, &names)
                    });
                    ins.execute((a, w, d, relative))?;
                }
            }
        }

        // --- tracks
        {
            let mut ins =
                tx.prepare("INSERT INTO track (id, name, length_ms, year) VALUES (?1, ?2, ?3, ?4)")?;
            let mut ins_w = tx.prepare(
                "INSERT OR IGNORE INTO track_work (track, work, partial, live) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for r in src.tracks.values() {
                ins.execute((&r.mbid, &r.name, r.length_ms, self.tracks[&r.mbid].year))?;
                for rel in &r.relationships {
                    if rel.kind == "performance" && rel.target_type == "work" && src.works.contains_key(&rel.target)
                    {
                        ins_w.execute((&r.mbid, &rel.target, rel.has_attr("partial"), rel.has_attr("live")))?;
                    }
                    if let Some(c) = &rel.target_credit
                        && rel.target_type == "artist"
                    {
                        names.insert(("artist", rel.target.clone(), c.clone()));
                    }
                }
                for c in &r.artist_credit {
                    names.insert(("artist", c.artist.clone(), c.name.clone()));
                }
            }
        }

        // --- albums, releases, tracks
        let mut album_releases: BTreeMap<&str, Vec<&mb::Release>> = BTreeMap::new();
        {
            let mut ins_a = tx.prepare(
                "INSERT OR IGNORE INTO album (id, title, year, artist_credit) VALUES (?1, ?2, ?3, ?4)",
            )?;
            let mut ins_r = tx.prepare("INSERT INTO release (id, album, title, date) VALUES (?1, ?2, ?3, ?4)")?;
            let mut ins_t = tx.prepare(
                "INSERT INTO mb_track (id, release, disc, position, track, title, length_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for rel in src.releases.values() {
                let rg = &rel.release_group;
                let year = rg.first_release_date.as_deref().and_then(mb::year);
                ins_a.execute((&rg.mbid, &rg.name, year, mb::credit_string(&rg.artist_credit)))?;
                ins_r.execute((&rel.mbid, &rg.mbid, &rel.name, rel.date()))?;
                // An album's own names (D15): its title and
                // its owned products' titles.
                names.insert(("album", rg.mbid.clone(), rg.name.clone()));
                names.insert(("album", rg.mbid.clone(), rel.name.clone()));
                album_releases.entry(rg.mbid.as_str()).or_default().push(rel);
                for m in &rel.media {
                    for t in &m.tracks {
                        ins_t.execute(params![
                            t.mbid, rel.mbid, m.position, t.position, t.recording, t.name, t.length_ms
                        ])?;
                        for c in &t.artist_credit {
                            names.insert(("artist", c.artist.clone(), c.name.clone()));
                        }
                    }
                }
                for c in rel.artist_credit.iter().chain(&rg.artist_credit) {
                    names.insert(("artist", c.artist.clone(), c.name.clone()));
                }
            }
        }

        {
            let mut set_cover = tx.prepare("UPDATE album SET cover = ?2 WHERE id = ?1")?;
            for (album, releases) in &album_releases {
                if let Some(cover) = crate::covers::choose(releases) {
                    set_cover.execute((album, cover.id))?;
                }
            }
        }

        // --- recordings and their credits
        let mut ins_credit = tx.prepare(
            "INSERT OR IGNORE INTO credit (subject_kind, subject_id, artist, role, instrument)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        let mut ins_path = tx.prepare(
            "INSERT OR IGNORE INTO path (result_kind, result_id, term_kind, term_id) VALUES (?1, ?2, ?3, ?4)",
        )?;
        let recordings = self.detect_recordings();
        // MB recording → the artists its owned MB tracks are credited to.
        let mut track_credits: HashMap<&str, BTreeSet<&str>> = HashMap::new();
        for t in src.releases.values().flat_map(|r| &r.media).flat_map(|m| &m.tracks) {
            track_credits.entry(t.recording.as_str()).or_default().extend(t.artist_credit.iter().map(|c| c.artist.as_str()));
        }
        let mut composer_first = tx.prepare("UPDATE work SET composer_first = 1 WHERE id = ?1")?;
        let mut recording_of_track: HashMap<&str, &str> = HashMap::new();
        let mut recording_root: BTreeMap<&str, Option<&str>> = BTreeMap::new();
        let mut recording_artists: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        {
            let mut ins_p =
                tx.prepare("INSERT INTO recording (id, work, year, length_ms) VALUES (?1, ?2, ?3, ?4)")?;
            let mut ins_pr = tx
                .prepare("INSERT INTO recording_track (recording, track, ord) VALUES (?1, ?2, ?3)")?;
            for (pid, tracks) in &recordings {
                let root = self.tracks[&tracks[0]].root.as_deref();
                let year = tracks.iter().filter_map(|r| self.tracks[r].year).min();
                let lengths: Vec<i64> = tracks.iter().filter_map(|r| src.tracks[r].length_ms).collect();
                let length = (!lengths.is_empty()).then(|| lengths.iter().sum::<i64>());
                ins_p.execute((pid, root, year, length))?;
                for (i, r) in tracks.iter().enumerate() {
                    ins_pr.execute((pid, r, i as i64))?;
                    recording_of_track.insert(r, pid);
                }
                recording_root.insert(pid, root);
                // A work-less recording's own name is its track's
                // (D15); others are named only by their works.
                ins_path.execute(("recording", pid, "recording", pid))?;
                if root.is_none() {
                    for r in tracks {
                        names.insert(("recording", pid.to_string(), src.tracks[r].name.clone()));
                    }
                }

                let credits = self.recording_credits(tracks);
                if let Some(root) = root {
                    let composers: Vec<(&str, &mb::Artist)> = credits
                        .iter()
                        .filter(|(_, role, _)| *role == Role::Composer)
                        .map(|(a, ..)| (*a, &src.artists[*a]))
                        .collect();
                    let performs = credits.iter().filter(|(_, role, _)| Role::PERFORMING.contains(role)).map(|(a, ..)| *a).collect();
                    let credited = tracks.iter().filter_map(|t| track_credits.get(t.as_str())).flatten().copied().collect();
                    if credits_composer(&composers, &credited, &performs) {
                        composer_first.execute([root])?;
                    }
                }
                let artists = recording_artists.entry(pid).or_default();
                for (a, role, instruments) in credits {
                    // One row per instrument; none without.
                    if instruments.is_empty() {
                        ins_credit.execute(("recording", pid, a, role.as_str(), None::<&str>))?;
                    }
                    for i in instruments {
                        ins_credit.execute(("recording", pid, a, role.as_str(), i))?;
                    }
                    ins_path.execute(("recording", pid, "artist", a))?;
                    artists.insert(a);
                }
                if let Some(root) = root {
                    for anc in self.ancestors[root].keys() {
                        ins_path.execute(("recording", pid, "work", anc))?;
                    }
                }
            }
        }

        // --- albums: their album artists, and paths from them and from
        // what all their recordings share (D15)
        let mut ins_album_artist =
            tx.prepare("INSERT OR IGNORE INTO album_artist (album, artist, ord) VALUES (?1, ?2, ?3)")?;
        for (album, releases) in &album_releases {
            let on_album: BTreeSet<&str> = releases
                .iter()
                .flat_map(|r| r.media.iter().flat_map(|m| &m.tracks))
                .filter_map(|t| recording_of_track.get(t.recording.as_str()).copied())
                .collect();
            let mut artists: BTreeSet<&str> = BTreeSet::new();
            for (i, c) in releases[0].release_group.artist_credit.iter().enumerate() {
                if known_artist(&c.artist) {
                    ins_album_artist.execute((album, &c.artist, i as i64))?;
                    artists.insert(&c.artist);
                }
            }
            let shared_artists = intersect(on_album.iter().map(|p| recording_artists[p].clone()));
            artists.extend(shared_artists);
            for a in artists {
                ins_path.execute(("album", album, "artist", a))?;
            }
            ins_path.execute(("album", album, "album", album))?;
            for p in on_album {
                ins_path.execute(("recording", p, "album", album))?;
            }
        }

        // --- credits of works
        for (w, credits) in &self.work_credits {
            for (a, role) in credits {
                ins_credit.execute(("work", w, a, role.as_str(), None::<&str>))?;
            }
        }

        // --- searchable names (D8), for entities we have, and results' own names
        {
            let mut ins = tx.prepare("INSERT INTO name (entity_kind, entity_id, name) VALUES (?1, ?2, ?3)")?;
            let mut ins_fts =
                tx.prepare("INSERT INTO name_fts (norm, entity_kind, entity_id) VALUES (?1, ?2, ?3)")?;
            for (kind, id, name) in &names {
                let known = match *kind {
                    "artist" => known_artist(id),
                    "work" => src.works.contains_key(id),
                    _ => true,
                };
                if known {
                    ins.execute((kind, id, name))?;
                    ins_fts.execute((fold(name), kind, id))?;
                }
            }
        }

        Ok((recordings.len(), album_releases.len()))
    }
}

/// A part's name as seen from an ancestor work (D12): `title` without a
/// leading name of the ancestor. "Piano Concerto no. 3 in D minor, op. 30: I.
/// Allegro ma non tanto" → "I. Allegro ma non tanto". Any of the ancestor's
/// names counts, case-insensitively, the longest first; only at a word
/// boundary, and only if something remains. Otherwise `title` unchanged.
fn relative_name(title: &str, ancestor_names: &[String]) -> String {
    let lower = title.to_lowercase();
    let mut names: Vec<&String> =
        ancestor_names.iter().filter(|n| !n.is_empty() && lower.starts_with(&n.to_lowercase())).collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
    for n in names {
        let rest: String = title.chars().skip(n.chars().count()).collect();
        if rest.chars().next().is_some_and(|c| !c.is_alphanumeric()) {
            let rest =
                rest.trim_start_matches(|c: char| matches!(c, ':' | ',' | '-' | '–' | '—') || c.is_whitespace());
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    title.to_string()
}

fn tracks_in_order(release: &mb::Release) -> Vec<&mb::MbTrack> {
    let mut media: Vec<&mb::Medium> = release.media.iter().collect();
    media.sort_by_key(|m| m.position);
    media
        .into_iter()
        .flat_map(|m| {
            let mut ts: Vec<&mb::MbTrack> = m.tracks.iter().collect();
            ts.sort_by_key(|t| t.position);
            ts
        })
        .collect()
}

/// Intersection of all sets; empty if there are none.
fn intersect<'s>(mut sets: impl Iterator<Item = BTreeSet<&'s str>>) -> BTreeSet<&'s str> {
    let Some(first) = sets.next() else { return BTreeSet::new() };
    sets.fold(first, |acc, s| acc.intersection(&s).copied().collect())
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

#[derive(Default)]
struct UnionFind {
    parent: HashMap<String, String>,
}

impl UnionFind {
    fn add(&mut self, x: &str) {
        self.parent.entry(x.to_string()).or_insert_with(|| x.to_string());
    }

    fn find(&mut self, x: &str) -> String {
        let p = self.parent[x].clone();
        if p == x {
            return p;
        }
        let root = self.find(&p);
        self.parent.insert(x.to_string(), root.clone());
        root
    }

    fn union(&mut self, a: &str, b: &str) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            // Deterministic: the smaller id becomes the representative.
            let (keep, merge) = if ra < rb { (ra, rb) } else { (rb, ra) };
            self.parent.insert(merge, keep);
        }
    }
}

/// The parent to climb to from `child` (D12): a work it is a movement of
/// before one it is a plain part of, never a collection; the smallest MBID
/// among equals, to be deterministic.
fn parent<'p>(parts: &'p BTreeMap<(String, String), PartKind>, child: &str) -> Option<&'p str> {
    parts
        .iter()
        .filter(|((_, c), _)| c == child)
        .filter_map(|((p, _), k)| match k {
            PartKind::Movement => Some((0, p.as_str())),
            PartKind::Plain => Some((1, p.as_str())),
            PartKind::Collection => None,
        })
        .min()
        .map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::{PartKind, Standing, parent, performers_by_credit, relative_name, standings};
    use crate::mb;

    fn parts(edges: &[(&str, &str, PartKind)]) -> BTreeMap<(String, String), PartKind> {
        edges.iter().map(|(p, c, k)| ((p.to_string(), c.to_string()), *k)).collect()
    }

    #[test]
    fn a_movement_climbs_to_its_cycle_rather_than_a_plain_parent() {
        // A soundtrack that lists the movement as a plain part sorts first.
        let edges = parts(&[("a-soundtrack", "romance", PartKind::Plain), ("b-concerto", "romance", PartKind::Movement)]);
        assert_eq!(parent(&edges, "romance"), Some("b-concerto"));
    }

    #[test]
    fn a_collection_is_never_climbed_to() {
        let only = parts(&[("a-collection", "song", PartKind::Collection)]);
        assert_eq!(parent(&only, "song"), None);
        let both = parts(&[("a-collection", "song", PartKind::Collection), ("b-cycle", "song", PartKind::Plain)]);
        assert_eq!(parent(&both, "song"), Some("b-cycle"));
    }

    #[test]
    fn equal_parents_are_decided_by_mbid() {
        let edges = parts(&[("b", "x", PartKind::Plain), ("a", "x", PartKind::Plain)]);
        assert_eq!(parent(&edges, "x"), Some("a"));
    }

    fn artist(id: &str, groups: &[&str]) -> mb::Artist {
        let rels: Vec<_> = groups
            .iter()
            .map(|g| serde_json::json!({"type": "member of band", "direction": "forward", "target_type": "artist", "target": g}))
            .collect();
        mb::parse(id, serde_json::json!({"mbid": id, "name": id, "relationships": rels})).unwrap()
    }

    #[test]
    fn credit_decides_main_folded_and_side() {
        let (member, guest, band) = (artist("member", &["band"]), artist("guest", &[]), artist("band", &[]));
        let performers = [("member", &member), ("guest", &guest), ("band", &band)];
        assert_eq!(
            standings(&performers, &["band".into()]),
            [Standing::Folded, Standing::Side, Standing::Main]
        );
    }

    #[test]
    fn credit_naming_no_performer_makes_all_main() {
        let (soloist, orchestra) = (artist("soloist", &[]), artist("orchestra", &[]));
        let performers = [("soloist", &soloist), ("orchestra", &orchestra)];
        assert_eq!(standings(&performers, &["composer".into()]), [Standing::Main, Standing::Main]);
    }

    fn set<'s>(ids: &[&'s str]) -> BTreeSet<&'s str> {
        ids.iter().copied().collect()
    }

    #[test]
    fn a_credited_band_performs_by_credit() {
        let by_credit = performers_by_credit(&["band"], &set(&[]), &set(&["lennon", "mccartney"]));
        assert_eq!(by_credit, set(&["band"]));
    }

    #[test]
    fn a_credited_composer_does_not_perform() {
        let credited = ["rachmaninov", "argerich", "chailly"];
        let by_credit = performers_by_credit(&credited, &set(&["argerich", "chailly"]), &set(&["rachmaninov"]));
        assert_eq!(by_credit, set(&[]));
    }

    #[test]
    fn a_credited_writer_performs_if_nobody_else_does() {
        let by_credit = performers_by_credit(&["songwriter"], &set(&[]), &set(&["songwriter"]));
        assert_eq!(by_credit, set(&["songwriter"]));
        let by_credit = performers_by_credit(&["songwriter", "band"], &set(&[]), &set(&["songwriter"]));
        assert_eq!(by_credit, set(&["band"]));
    }

    fn names(ns: &[&str]) -> Vec<String> {
        ns.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn strips_any_ancestor_name_case_insensitively() {
        let anc = names(&["Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30", "Piano Concerto no. 3 in D minor, op. 30"]);
        assert_eq!(relative_name("Piano Concerto No. 3 in D minor, Op. 30: I. Allegro", &anc), "I. Allegro");
        assert_eq!(relative_name("Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30: II. Intermezzo", &anc), "II. Intermezzo");
    }

    #[test]
    fn only_at_a_word_boundary_and_never_to_nothing() {
        let anc = names(&["Sonata op. 3"]);
        assert_eq!(relative_name("Sonata op. 31: I. Allegro", &anc), "Sonata op. 31: I. Allegro");
        assert_eq!(relative_name("Sonata op. 3", &anc), "Sonata op. 3");
        assert_eq!(relative_name("I. Allegro", &anc), "I. Allegro");
    }
}
