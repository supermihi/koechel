//! The result tree as lines, for the Rust clients that print it: headers,
//! recording rows, dividers before the results without a key and before the
//! indirect results that follow direct ones (which look no weaker). A line leaves out
//! what the pills and its enclosing headers say (D46). A group whose only
//! member is a group shares its header with it, and so does a single result
//! that would say nothing beyond its length: the line is the result's,
//! headed by the groups.

use std::collections::HashSet;

use crate::display::names;
use koechel_api::{
    AlbumRow, ArtistRef, Counts, Entity, EntityKey, EntityKind, Group, GroupKey, Node, RecordingRow, Pill, ResultNode, Results,
};

#[derive(Debug, Clone)]
pub enum Item {
    /// The results that follow at this level do not have this key; `None`:
    /// they are indirect, the ones before are not.
    Divider(Option<GroupKey>),
    Group(Header),
    Result(ResultNode),
}

/// The header of a group, or of a chain of groups each the only member of
/// the one before: one step per group, outermost first.
#[derive(Debug, Clone)]
pub struct Header {
    pub steps: Vec<Group>,
}

impl Header {
    /// The innermost group: its nodes are the header's members.
    pub fn contents(&self) -> &Group {
        self.steps.last().expect("a header has a step")
    }

    pub fn entities(&self) -> impl Iterator<Item = &Entity> {
        self.steps.iter().flat_map(|g| &g.keys)
    }

    /// The album it is a group of, if any.
    pub fn album(&self) -> Option<&AlbumRow> {
        self.entities().find_map(|e| match e {
            Entity::Album(a) => Some(a),
            Entity::Artist(_) | Entity::Work(_) => None,
        })
    }

    /// Whether it is an album that only contains results.
    pub fn indirect(&self) -> bool {
        self.steps.iter().any(|g| g.indirect)
    }

    /// What it says about its contents: an album's "contains n of m" (empty
    /// for complete albums), else the number of recordings.
    pub fn note(&self) -> String {
        let g = self.steps.iter().find(|g| matches!(g.keys[0], Entity::Album(_)));
        note(g.unwrap_or(self.contents()))
    }

    /// The steps that say something beyond `known`, each with what it adds:
    /// a step is left out if all its keys are known, unless it is the only
    /// one.
    pub fn shown(&self, known: &Known) -> Vec<Shown<'_>> {
        let mut known = known.clone();
        let mut out = vec![];
        for step in &self.steps {
            let key = &step.keys[0];
            let named = if step.by.is_artist() {
                let all = artists(step);
                let left = known.left(&all, &all);
                (!left.is_empty()).then(|| names(&left, ", "))
            } else {
                Some(key.name().to_string())
            };
            if let Some(name) = named {
                let composers = match key {
                    Entity::Work(w) => {
                        let composers: Vec<&ArtistRef> = w.composers.iter().collect();
                        names(&known.left(&composers, &composers), ", ")
                    }
                    Entity::Artist(_) | Entity::Album(_) => String::new(),
                };
                let by = match key {
                    Entity::Album(a) => known.credit(a).unwrap_or_default(),
                    Entity::Artist(_) | Entity::Work(_) => String::new(),
                };
                let year = match key {
                    Entity::Album(a) => a.year.filter(|y| !known.years.contains(y)),
                    Entity::Artist(_) | Entity::Work(_) => None,
                };
                let composer_first = matches!(key, Entity::Work(w) if w.composer_first);
                out.push(Shown { step, composers, composer_first, name, by, year });
            }
            for e in &step.keys {
                known.push(e);
            }
        }
        if out.is_empty() {
            let step = &self.steps[0];
            out.push(Shown { step, composers: String::new(), composer_first: false, name: names(&artists(step), ", "), by: String::new(), year: None });
        }
        out
    }
}

/// The keys of a group that are artists.
fn artists(g: &Group) -> Vec<&ArtistRef> {
    g.keys
        .iter()
        .filter_map(|e| match e {
            Entity::Artist(a) => Some(a),
            Entity::Work(_) | Entity::Album(_) => None,
        })
        .collect()
}

/// A step of a header as shown: its keys' names, what tells them apart
/// and an album's year, each without what is known. A work's composers
/// go around its title as on a row ([`around_title`]), so that grouping by
/// work lifts the row's first line into the header unchanged.
#[derive(Debug, Clone)]
pub struct Shown<'a> {
    pub step: &'a Group,
    pub composers: String,
    pub composer_first: bool,
    pub name: String,
    pub by: String,
    pub year: Option<i32>,
}

/// What a line need not repeat: the pills and what its enclosing headers say.
#[derive(Debug, Clone, Default)]
pub struct Known {
    /// Named alone: artist pills, artist keys.
    artists: HashSet<String>,
    /// Named together: an album's artist credit, a work's composers.
    together: Vec<HashSet<String>>,
    albums: HashSet<String>,
    /// Albums' years.
    years: Vec<i32>,
    /// Whether a work is.
    work: bool,
}

impl Known {
    pub fn new<'a>(pills: &[Pill], within: impl IntoIterator<Item = &'a Entity>) -> Self {
        let mut k = Known::default();
        for p in pills {
            if let Pill::Artist(id) = p {
                k.artists.insert(id.clone());
            }
        }
        for e in within {
            k.push(e);
        }
        k
    }

    fn push(&mut self, e: &Entity) {
        match e {
            Entity::Artist(a) => {
                self.artists.insert(a.id.clone());
            }
            Entity::Work(w) => {
                self.work = true;
                self.together.push(w.composers.iter().map(|a| a.id.clone()).collect());
            }
            Entity::Album(a) => {
                self.albums.insert(a.id.clone());
                self.years.extend(a.year);
                self.together.push(a.artists.iter().map(|a| a.id.clone()).collect());
            }
        }
    }

    /// `list` without the known artists, where `list` is part of `all`, the
    /// artists named in the same place. Artists named together are known
    /// only if they name exactly those of `all` they are among, so that an
    /// album credited to a duo does not hide one of them on a solo track.
    pub fn left<'a>(&self, list: &[&'a ArtistRef], all: &[&ArtistRef]) -> Vec<&'a ArtistRef> {
        let ids = |l: &[&ArtistRef]| l.iter().map(|a| a.id.clone()).collect::<HashSet<_>>();
        let (part, whole) = (ids(list), ids(all));
        if !part.is_empty() && self.together.iter().any(|t| part.is_subset(t) && t.is_subset(&whole)) {
            return vec![];
        }
        list.iter().copied().filter(|a| !self.artists.contains(&a.id)).collect()
    }

    /// An album's artist credit as far as it is not known: as printed if
    /// none of it is, `None` if all of it is.
    pub fn credit(&self, a: &AlbumRow) -> Option<String> {
        let all: Vec<&ArtistRef> = a.artists.iter().collect();
        let left = self.left(&all, &all);
        if left.len() == all.len() {
            Some(a.artist.clone()).filter(|s| !s.is_empty())
        } else if left.is_empty() {
            None
        } else {
            Some(names(&left, ", "))
        }
    }

    /// Whether an enclosing header is this album.
    pub fn album(&self, id: &str) -> bool {
        self.albums.contains(id)
    }

    /// A year unless an enclosing album has it.
    pub fn year(&self, y: Option<i32>) -> Option<i32> {
        y.filter(|y| !self.years.contains(y))
    }

    /// What a recording row shows.
    pub fn credits<'a>(&self, p: &'a RecordingRow) -> Credits<'a> {
        let (c, m) = (p.composers(), p.performers());
        let all: Vec<&ArtistRef> = c.iter().chain(&m).copied().collect();
        let side = p.side_performers();
        // Under its work, the performers say which recording it is, even
        // if they are known and the row names nothing.
        let title = !self.work || m.is_empty();
        Credits {
            title,
            composers: self.left(&c, &all),
            performers: self.left(&m, &all),
            side: self.left(&side, &side),
            year: self.year(p.year),
        }
    }
}

/// What a recording row shows: the work's title and composers (`title`),
/// main performers, side performers (D32: by default only their number), the
/// year.
#[derive(Debug, Clone)]
pub struct Credits<'a> {
    pub title: bool,
    pub composers: Vec<&'a ArtistRef>,
    pub performers: Vec<&'a ArtistRef>,
    pub side: Vec<&'a ArtistRef>,
    pub year: Option<i32>,
}

impl Credits<'_> {
    /// Whether the row would show only its length and side performers.
    pub fn says_nothing(&self) -> bool {
        !self.title && self.composers.is_empty() && self.performers.is_empty() && self.year.is_none()
    }
}

#[derive(Debug, Clone)]
pub struct Line {
    pub item: Item,
    /// Identifies the line in the tree, also across queries.
    pub path: String,
    /// The path of the enclosing group.
    pub parent: Option<String>,
    /// The number of enclosing headers.
    pub depth: usize,
    /// The keys of the enclosing groups, the heading's included.
    pub within: Vec<Entity>,
    /// For a result, the groups whose only content it is, shown in its
    /// place when it would say nothing else.
    pub heading: Option<Header>,
}

impl Line {
    /// Its entity (for a header its album, else its first key); `None` for
    /// dividers. A recording's details are fetched by it.
    pub fn entity(&self) -> Option<EntityKey> {
        match &self.item {
            Item::Divider(_) => None,
            Item::Group(h) => Some(h.album().map_or(h.steps[0].keys[0].pill(), |a| Pill::Album(a.id.clone())).key()),
            Item::Result(r) => Some(row_key(&r.row)),
        }
    }

    /// Its recording, if it is a result.
    pub fn recording(&self) -> Option<&RecordingRow> {
        match &self.item {
            Item::Result(r) => Some(&r.row),
            Item::Divider(_) | Item::Group(_) => None,
        }
    }

    /// The recording whose track list it can show: only one whose tracks
    /// say more than its line, several or a part of its work (D53).
    pub fn tracklist(&self) -> Option<&RecordingRow> {
        self.recording().filter(|p| p.tracks > 0)
    }

    /// Whether the line stands for the entity; a header stands
    /// for all its keys, and so does a result for its heading's.
    pub fn is(&self, entity: &EntityKey) -> bool {
        let stands = |h: &Header| h.entities().any(|e| e.pill().key() == *entity);
        self.heading.as_ref().is_some_and(stands)
            || match &self.item {
                Item::Divider(_) => false,
                Item::Group(h) => stands(h),
                Item::Result(r) => row_key(&r.row) == *entity,
            }
    }

    pub fn indirect(&self) -> bool {
        match &self.item {
            Item::Divider(_) => false,
            Item::Group(h) => h.indirect(),
            Item::Result(r) => !r.via.is_empty(),
        }
    }

    /// What the line need not repeat: `pills` and the enclosing groups.
    pub fn known(&self, pills: &[Pill]) -> Known {
        Known::new(pills, &self.within)
    }

    /// What its heading need not repeat: `known` without the heading.
    pub fn known_outside(&self, pills: &[Pill]) -> Known {
        let n = self.heading.as_ref().map_or(0, |h| h.entities().count());
        Known::new(pills, &self.within[..self.within.len() - n])
    }

    /// Whether an enclosing group is of this kind.
    pub fn within_kind(&self, kind: EntityKind) -> bool {
        self.within.iter().any(|e| e.pill().kind() == kind)
    }

    /// "via album …", for results that are indirect by an album's title.
    pub fn via(&self) -> Option<String> {
        match &self.item {
            Item::Result(r) if !r.via.is_empty() => {
                Some(format!("via album {}", r.via.iter().map(|a| a.title.as_str()).collect::<Vec<_>>().join(", ")))
            }
            _ => None,
        }
    }

    /// What a recording's line says about the albums it is on, beyond
    /// those that an enclosing header or "via album" names (D53): "on
    /// Abbey Road", "also on 2 albums"; with `full` (on selection or
    /// hover), each by title. `None` if there is nothing to say.
    pub fn albums(&self, pills: &[Pill], full: bool) -> Option<String> {
        let Item::Result(r) = &self.item else { return None };
        let known = self.known(pills);
        let named = |id: &str| known.album(id) || r.via.iter().any(|a| a.id == id);
        let others: Vec<&str> = r.row.owned_on.iter().filter(|a| !named(&a.id)).map(|a| a.title.as_str()).collect();
        if full && others.len() > 1 {
            let also = if others.len() < r.row.owned_on.len() { "also " } else { "" };
            return Some(format!("{also}on {}", others.join(", ")));
        }
        let also = if others.len() < r.row.owned_on.len() { "also " } else { "" };
        match others.as_slice() {
            [] => None,
            [one] => Some(format!("{also}on {one}")),
            all => Some(format!("{also}on {}", count(all.len(), "album"))),
        }
    }
}

/// Identifies a row's recording.
pub fn row_key(row: &RecordingRow) -> EntityKey {
    EntityKey { kind: EntityKind::Recording, id: row.id.clone() }
}

/// What a group's header says about its contents; empty for complete albums.
pub fn note(g: &Group) -> String {
    match &g.keys[0] {
        Entity::Album(a) if g.matches == 0 || g.matches >= a.recordings => String::new(),
        Entity::Album(a) => format!("contains {} of {}", g.matches, a.recordings),
        Entity::Artist(_) | Entity::Work(_) => count(g.matches as usize, "recording"),
    }
}

/// Whether a node is indirect: an indirect album, a borrowing recording, or
/// a group of nothing else. These rank last on their level.
fn indirect(node: &Node) -> bool {
    match node {
        Node::Group(g) => g.indirect || (!g.nodes.is_empty() && g.nodes.iter().all(indirect)),
        Node::Result(r) => !r.via.is_empty(),
    }
}

/// The text of a divider. Pills are no performer keys, hence "other".
pub fn divider(key: Option<GroupKey>, pills: &[Pill]) -> String {
    let Some(key) = key else { return "indirect results".into() };
    // Every recording is on some album, but with an album pill only that
    // one is a key.
    if key == GroupKey::Album {
        return "not on a matching album".into();
    }
    let other = key == GroupKey::Performer && pills.iter().any(|p| matches!(p, Pill::Artist(_)));
    format!("no {}{}", if other { "other " } else { "" }, key.as_str())
}

/// "composer › work"; empty for no grouping.
pub fn grouping_name(keys: &[GroupKey]) -> String {
    keys.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(" › ")
}

/// A year, "?" if unknown.
pub fn year(y: Option<i32>) -> String {
    y.map_or("?".into(), |y| y.to_string())
}

/// "4:05", "1:02:03".
pub fn duration(ms: i64) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// "1 album", "2 albums".
pub fn count(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

/// The lines of the tree, as grouped by `keys` (those of the query), with
/// the contents of the groups whose path is `open`; `pills` are known.
pub fn outline(results: &Results, keys: &[GroupKey], pills: &[Pill], open: impl Fn(&str) -> bool) -> Vec<Line> {
    let mut out = vec![];
    level(&results.nodes, keys, pills, &[], None, &open, &mut out);
    out
}

/// What the results hold (D53), without what there is none of:
/// "1 album · 17 recordings · 17 works · 3 composers · 1 performer".
/// Indirect results are counted separately.
pub fn summary(c: &Counts) -> String {
    let parts = [
        (c.albums, "album"),
        (c.recordings, "recording"),
        (c.works, "work"),
        (c.composers, "composer"),
        (c.performers, "performer"),
    ];
    let shown: Vec<String> = parts.iter().filter(|(n, _)| *n > 0).map(|(n, what)| count(*n as usize, what)).collect();
    if shown.is_empty() { count(0, "recording") } else { shown.join(" · ") }
}

fn level(
    nodes: &[Node],
    keys: &[GroupKey],
    pills: &[Pill],
    within: &[Entity],
    parent: Option<(&str, usize)>,
    open: &impl Fn(&str) -> bool,
    out: &mut Vec<Line>,
) {
    let line = |item, id: String| Line {
        item,
        path: parent.map_or(id.clone(), |(p, _)| format!("{p}/{id}")),
        parent: parent.map(|(p, _)| p.to_string()),
        depth: parent.map_or(0, |(_, d)| d + 1),
        within: within.to_vec(),
        heading: None,
    };
    let mut keys = keys;
    // Within the results with and without a key: whether there were direct
    // ones, and whether the indirect ones were set apart.
    let (mut direct, mut apart) = (false, false);
    for node in nodes {
        // A node that is no group by the level's key starts the keyless ones.
        while let Some((&key, rest)) = keys.split_first() {
            if matches!(node, Node::Group(g) if g.by == key) {
                break;
            }
            out.push(line(Item::Divider(Some(key)), format!("no {}", key.as_str())));
            keys = rest;
            (direct, apart) = (false, false);
        }
        if !indirect(node) {
            direct = true;
        } else if direct && !apart {
            out.push(line(Item::Divider(None), format!("indirect {}", keys.len())));
            apart = true;
        }
        match node {
            Node::Group(g) => {
                let mut inner = keys.get(1..).unwrap_or_default();
                let mut steps = vec![g.clone()];
                // A group whose only member is a group shares its header.
                while let [Node::Group(g)] = steps.last().unwrap().nodes.as_slice() {
                    inner = after(inner, g.by);
                    steps.push(g.clone());
                }
                let header = Header { steps };
                let id = header.steps.iter().map(step_id).collect::<Vec<_>>().join(" › ");
                let contents: Vec<Node> = header.contents().nodes.clone();
                let within = [within, &header.entities().cloned().collect::<Vec<_>>()].concat();
                if let Some(r) = lone(&contents, pills, &within) {
                    let mut l = line(Item::Result(r), id);
                    l.within = within;
                    l.heading = Some(header);
                    out.push(l);
                    continue;
                }
                let l = line(Item::Group(header), id);
                let (path, depth) = (l.path.clone(), l.depth);
                out.push(l);
                if open(&path) {
                    level(&contents, inner, pills, &within, Some((&path, depth)), open, out);
                }
            }
            Node::Result(r) => out.push(line(Item::Result(r.clone()), row_key(&r.row).to_string())),
        }
    }
}

/// The only result among `nodes` if, under `within`, its row would say
/// nothing but its length and side performers. Only direct ones: "via
/// album" is something to say.
fn lone(nodes: &[Node], pills: &[Pill], within: &[Entity]) -> Option<ResultNode> {
    let [Node::Result(r)] = nodes else { return None };
    (r.via.is_empty() && Known::new(pills, within).credits(&r.row).says_nothing()).then(|| r.clone())
}

/// `keys` after `key`, the key of a group among them.
fn after(keys: &[GroupKey], key: GroupKey) -> &[GroupKey] {
    keys.iter().position(|k| *k == key).map_or(keys, |i| &keys[i + 1..])
}

/// "composer=artist:…+artist:…".
fn step_id(g: &Group) -> String {
    let keys = g.keys.iter().map(|e| e.pill().to_string()).collect::<Vec<_>>().join("+");
    format!("{}={keys}", g.by.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use koechel_api::{Credit, Role, WorkRow};

    fn artist(name: &str) -> ArtistRef {
        ArtistRef { id: name.to_lowercase(), name: name.into() }
    }

    fn rec(id: &str, credits: &[(&str, Role)]) -> Node {
        let credits = credits.iter().map(|(n, role)| Credit { artist: artist(n), role: *role, instruments: vec![] }).collect();
        let row = RecordingRow { id: id.into(), work: "Song".into(), work_id: None, mb_recording_id: None, composer_first: false, credits, year: Some(1969), length_ms: None, owned_on: vec![], tracks: 1 };
        Node::Result(ResultNode { row, via: vec![] })
    }

    fn group(by: GroupKey, key: Entity, nodes: Vec<Node>) -> Node {
        Node::Group(Group { by, keys: vec![key], indirect: false, matches: 1, length_ms: None, nodes })
    }

    fn album(nodes: Vec<Node>) -> Node {
        let a = AlbumRow {
            id: "abbey".into(),
            title: "Abbey Road".into(),
            artist: "The Beatles".into(),
            artists: vec![artist("Beatles")],
            year: Some(1969),
            recordings: 17,
            length_ms: None,
            cover: None, owned_via: None,
        };
        group(GroupKey::Album, Entity::Album(a), nodes)
    }

    fn work(nodes: Vec<Node>) -> Node {
        let w = WorkRow { id: "maxwell".into(), title: "Maxwell".into(), composers: vec![artist("Lennon"), artist("McCartney")], composer_first: false };
        group(GroupKey::Work, Entity::Work(w), nodes)
    }

    /// A group of the artists, as the server merges them.
    fn by(key: GroupKey, names: &[&str], nodes: Vec<Node>) -> Node {
        let keys = names.iter().map(|n| Entity::Artist(artist(n))).collect();
        Node::Group(Group { by: key, keys, indirect: false, matches: 1, length_ms: None, nodes })
    }

    const MAXWELL: &[(&str, Role)] = &[("Beatles", Role::Performer), ("Lennon", Role::Composer), ("McCartney", Role::Composer)];

    fn lines(nodes: Vec<Node>, keys: &[GroupKey]) -> Vec<Line> {
        outline(&Results { nodes, ..Default::default() }, keys, &[], |_| true)
    }

    #[test]
    fn a_single_child_shares_the_header() {
        use GroupKey::*;
        let composers = by(Composer, &["Lennon", "McCartney"], vec![rec("p", MAXWELL), rec("q", MAXWELL)]);
        let tree = vec![album(vec![work(vec![composers])])];
        let lines = lines(tree, &[Album, Work, Composer]);
        assert_eq!(lines.len(), 3, "one header, two rows: {lines:#?}");
        let Item::Group(h) = &lines[0].item else { panic!() };
        assert_eq!(h.steps.iter().map(|g| g.keys.len()).collect::<Vec<_>>(), [1, 1, 2]);
        assert_eq!(lines[1].depth, 1);
        assert_eq!(lines[1].parent.as_deref(), Some(lines[0].path.as_str()));
        // The composers are the work's, so the header does not name them.
        let shown = h.shown(&Known::default());
        assert_eq!(shown.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Abbey Road", "Maxwell"]);
        assert_eq!(shown[1].composers, "Lennon, McCartney");
    }

    #[test]
    fn a_row_does_not_repeat_its_albums_credit_and_year() {
        use GroupKey::*;
        let lines = lines(vec![album(vec![rec("a", MAXWELL), rec("b", MAXWELL)])], &[Album]);
        let Item::Result(r) = &lines[1].item else { panic!() };
        let c = lines[1].known(&[]).credits(&r.row);
        assert!(c.performers.is_empty() && c.year.is_none(), "{c:?}");
        assert_eq!(names(&c.composers, ", "), "Lennon, McCartney");
    }

    #[test]
    fn a_duo_album_does_not_hide_a_solo_performer() {
        let duo = AlbumRow {
            id: "duo".into(),
            title: "Duo".into(),
            artist: "Argerich & Freire".into(),
            artists: vec![artist("Argerich"), artist("Freire")],
            year: None,
            recordings: 2,
            length_ms: None,
            cover: None, owned_via: None,
        };
        let known = Known::new(&[], &[Entity::Album(duo)]);
        let solo = RecordingRow {
            id: "s".into(),
            work: "Scherzo".into(),
            work_id: None,
            mb_recording_id: None,
            composer_first: true,
            credits: vec![Credit { artist: artist("Argerich"), role: Role::Soloist, instruments: vec![] }, Credit { artist: artist("Chopin"), role: Role::Composer, instruments: vec![] }],
            year: None,
            length_ms: None,
            owned_on: vec![],
            tracks: 1,
        };
        assert_eq!(names(&known.credits(&solo).performers, ""), "Argerich");
        let mut both = solo.clone();
        both.credits.push(Credit { artist: artist("Freire"), role: Role::Soloist, instruments: vec![] });
        assert!(known.credits(&both).performers.is_empty());
    }

    #[test]
    fn a_lone_row_that_would_say_nothing_shares_the_header() {
        use GroupKey::*;
        let side = [MAXWELL, &[("Martin", Role::Side)]].concat();
        let lines = lines(vec![work(vec![album(vec![by(Composer, &["Lennon", "McCartney"], vec![rec("a", &side)])])])], &[Work, Album, Composer]);
        assert_eq!(lines.len(), 1, "{lines:#?}");
        let Item::Result(r) = &lines[0].item else { panic!() };
        let h = lines[0].heading.as_ref().expect("a heading");
        assert_eq!(h.steps.len(), 3);
        assert_eq!(lines[0].known(&[]).credits(&r.row).side.len(), 1);
        assert_eq!(lines[0].entity().map(|e| e.to_string()).as_deref(), Some("recording:a"));
        assert!(lines[0].is(&Pill::Album("abbey".into()).key()));
    }

    #[test]
    fn an_album_without_the_album_key_follows_a_divider() {
        use GroupKey::*;
        let tree = vec![by(Composer, &["Lennon", "McCartney"], vec![rec("a", MAXWELL)]), album(vec![rec("a", MAXWELL), rec("b", MAXWELL)])];
        let lines = lines(tree, &[Composer]);
        assert!(matches!(lines[2].item, Item::Divider(Some(Composer))), "{lines:#?}");
        assert!(matches!(&lines[3].item, Item::Group(h) if h.album().is_some()), "{lines:#?}");
        assert_eq!((lines.len(), lines[4].depth), (6, 1), "its recordings below it: {lines:#?}");
    }

    #[test]
    fn indirect_results_after_direct_ones_follow_a_divider() {
        let borrowing = |id: &str| {
            let Node::Result(mut r) = rec(id, MAXWELL) else { unreachable!() };
            r.via = vec![koechel_api::AlbumRef { id: "abbey".into(), title: "Abbey Road".into(), cover: None }];
            Node::Result(r)
        };
        let lines = lines(vec![rec("a", MAXWELL), borrowing("b"), borrowing("c")], &[]);
        assert_eq!(lines.len(), 4, "{lines:#?}");
        assert!(matches!(lines[1].item, Item::Divider(None)), "{lines:#?}");
        // Without direct results, nothing is set apart.
        assert!(!self::lines(vec![borrowing("b")], &[]).iter().any(|l| matches!(l.item, Item::Divider(_))));
    }

    #[test]
    fn a_line_names_the_albums_no_header_and_no_via_names() {
        use koechel_api::AlbumRef;
        let on = |albums: &[&str], via: &[&str]| {
            let Node::Result(mut r) = rec("a", MAXWELL) else { unreachable!() };
            let r#ref = |id: &&str| AlbumRef { id: id.to_lowercase(), title: id.to_string(), cover: None };
            r.row.owned_on = albums.iter().map(r#ref).collect();
            r.via = via.iter().map(r#ref).collect();
            Node::Result(r)
        };
        let albums = |nodes: Vec<Node>, keys: &[GroupKey], full: bool| lines(nodes, keys).iter().find_map(|l| l.albums(&[], full));
        assert_eq!(albums(vec![on(&["Abbey"], &[])], &[], false).as_deref(), Some("on Abbey"));
        assert_eq!(albums(vec![on(&["Abbey"], &["Abbey"])], &[], false), None, "via says it");
        assert_eq!(albums(vec![album(vec![on(&["Abbey"], &[]), on(&["Abbey"], &[])])], &[GroupKey::Album], false), None, "the header says it");
        let two = || vec![album(vec![on(&["Abbey", "Hits", "More"], &[]), on(&["Abbey"], &[])])];
        assert_eq!(albums(two(), &[GroupKey::Album], false).as_deref(), Some("also on 2 albums"));
        assert_eq!(albums(two(), &[GroupKey::Album], true).as_deref(), Some("also on Hits, More"));
    }

    #[test]
    fn a_lone_row_that_says_something_stays() {
        use GroupKey::*;
        // Under its work alone, the row names the Beatles.
        let lines = lines(vec![work(vec![rec("a", MAXWELL)])], &[Work]);
        assert_eq!(lines.len(), 2);
        assert!(lines[1].heading.is_none());
    }
}
