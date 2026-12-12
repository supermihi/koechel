//! The result tree as lines, for clients that print it: headers, rows and
//! dividers before the results without a key. A line says only what the
//! pills and its enclosing headers do not (D48): sibling groups with the same
//! contents share a header, and so does a chain of groups each with a single
//! group inside. A single result that would say nothing beyond its length
//! shares the header too: the line is the result's, headed by the groups.

use std::collections::{BTreeSet, HashSet};

use crate::{
    AlbumRow, ArtistRef, Entity, EntityKey, EntityKind, Group, GroupKey, Node, PerformanceRow, Pill, ResultNode, Results, Row, names,
};

#[derive(Debug, Clone)]
pub enum Item {
    /// The results that follow at this level do not have this key.
    Divider(GroupKey),
    Group(Header),
    Result(ResultNode),
}

/// The header of one or more groups with the same contents: one step per
/// level, outermost first.
#[derive(Debug, Clone)]
pub struct Header {
    pub steps: Vec<Step>,
}

/// Sibling groups with the same contents: one group, or several artists.
#[derive(Debug, Clone)]
pub struct Step {
    pub by: GroupKey,
    pub groups: Vec<Group>,
}

impl Step {
    pub fn keys(&self) -> impl Iterator<Item = &Entity> {
        self.groups.iter().map(|g| &g.key)
    }
}

impl Header {
    /// The innermost group: its nodes are the header's members.
    pub fn contents(&self) -> &Group {
        &self.steps.last().expect("a header has a step").groups[0]
    }

    pub fn entities(&self) -> impl Iterator<Item = &Entity> {
        self.steps.iter().flat_map(Step::keys)
    }

    /// The album it is a group of, if any: its details are the tracklist.
    pub fn album(&self) -> Option<&AlbumRow> {
        self.entities().find_map(|e| match e {
            Entity::Album(a) => Some(a),
            Entity::Artist(_) | Entity::Work(_) => None,
        })
    }

    /// Whether it is an album that only contains results.
    pub fn indirect(&self) -> bool {
        self.steps.iter().flat_map(|s| &s.groups).any(|g| g.indirect)
    }

    /// What it says about its contents: an album's "contains n of m" (empty
    /// for complete albums), else the number of performances.
    pub fn note(&self) -> String {
        let g = self.steps.iter().flat_map(|s| &s.groups).find(|g| matches!(g.key, Entity::Album(_)));
        g.unwrap_or(self.contents()).note()
    }

    /// The steps that say something beyond `known`, each with what it adds:
    /// a step is left out if all its keys are known, unless it is the only
    /// one.
    pub fn shown(&self, known: &Known) -> Vec<Shown<'_>> {
        let mut known = known.clone();
        let mut out = vec![];
        for step in &self.steps {
            let named = if step.by.is_artist() {
                let all: Vec<&ArtistRef> = step.keys().filter_map(Entity::artist).collect();
                let left = known.left(&all, &all);
                (!left.is_empty()).then(|| names(&left, ", "))
            } else {
                Some(step.groups[0].key.name().to_string())
            };
            if let Some(name) = named {
                let key = &step.groups[0].key;
                let by = match key {
                    Entity::Work(w) => {
                        let composers: Vec<&ArtistRef> = w.composers.iter().collect();
                        names(&known.left(&composers, &composers), ", ")
                    }
                    Entity::Album(a) => known.credit(a).unwrap_or_default(),
                    Entity::Artist(_) => String::new(),
                };
                let year = match key {
                    Entity::Album(a) => a.year.filter(|y| !known.years.contains(y)),
                    Entity::Artist(_) | Entity::Work(_) => None,
                };
                out.push(Shown { step, name, by, year });
            }
            for e in step.keys() {
                known.push(e);
            }
        }
        if out.is_empty() {
            let step = &self.steps[0];
            let all: Vec<&ArtistRef> = step.keys().filter_map(Entity::artist).collect();
            out.push(Shown { step, name: names(&all, ", "), by: String::new(), year: None });
        }
        out
    }
}

/// A step of a header as shown: its keys' names, what tells them apart
/// (a work's composers, an album's credit) and an album's year, each
/// without what is known.
#[derive(Debug, Clone)]
pub struct Shown<'a> {
    pub step: &'a Step,
    pub name: String,
    pub by: String,
    pub year: Option<i32>,
}

impl Entity {
    fn artist(&self) -> Option<&ArtistRef> {
        match self {
            Entity::Artist(a) => Some(a),
            Entity::Work(_) | Entity::Album(_) => None,
        }
    }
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

    /// What a performance row shows.
    pub fn credits<'a>(&self, p: &'a PerformanceRow) -> Credits<'a> {
        let (c, m) = (p.composers(), p.performers());
        let all: Vec<&ArtistRef> = c.iter().chain(&m).copied().collect();
        let side = p.side_performers();
        // Under its work, the performers say which performance it is, even
        // if they are known and the row names nothing.
        let title = !self.work || m.is_empty();
        Credits {
            title,
            composers: self.left(&c, &all),
            performers: self.left(&m, &all),
            side: self.left(&side, &side).len(),
            year: self.year(p.year),
        }
    }
}

/// What a performance row shows: the work's title and composers (`title`),
/// main performers, the number of side performers, the year.
#[derive(Debug, Clone)]
pub struct Credits<'a> {
    pub title: bool,
    pub composers: Vec<&'a ArtistRef>,
    pub performers: Vec<&'a ArtistRef>,
    pub side: usize,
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
    /// dividers. Details are fetched by it.
    pub fn entity(&self) -> Option<EntityKey> {
        match &self.item {
            Item::Divider(_) => None,
            Item::Group(h) => Some(h.album().map_or(h.steps[0].groups[0].key.pill(), |a| Pill::Album(a.id.clone())).key()),
            Item::Result(r) => Some(row_key(&r.row)),
        }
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
}

/// Identifies a row's entity.
pub fn row_key(row: &Row) -> EntityKey {
    let kind = match row {
        Row::Performance(_) => EntityKind::Performance,
        Row::Album(_) => EntityKind::Album,
    };
    EntityKey { kind, id: row.id().to_string() }
}

impl Group {
    /// What its header says about its contents; empty for complete albums.
    pub fn note(&self) -> String {
        match &self.key {
            Entity::Album(a) if self.matches == 0 || self.matches >= a.performances => String::new(),
            Entity::Album(a) => format!("contains {} of {}", self.matches, a.performances),
            Entity::Artist(_) | Entity::Work(_) => count(self.matches as usize, "performance"),
        }
    }
}

impl GroupKey {
    /// The text of a divider. Pills are no performer keys, hence "other".
    pub fn divider(self, pills: &[Pill]) -> String {
        // Every performance is on some album, but that may be hidden.
        if self == GroupKey::Album {
            return "not on a matching album".into();
        }
        let other = self == GroupKey::Performer && pills.iter().any(|p| matches!(p, Pill::Artist(_)));
        format!("no {}{}", if other { "other " } else { "" }, self.as_str())
    }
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

impl Results {
    /// The lines of the tree, as grouped by `keys` (those of the query), with
    /// the contents of the groups whose path is `open`; `pills` are known.
    pub fn outline(&self, keys: &[GroupKey], pills: &[Pill], open: impl Fn(&str) -> bool) -> Vec<Line> {
        let mut out = vec![];
        level(&self.nodes, keys, pills, &[], None, &open, &mut out);
        out
    }

    /// Top-level groups, then distinct album rows and performances:
    /// "3 albums · 6 performances".
    pub fn summary(&self, keys: &[GroupKey]) -> String {
        let rows = self.rows();
        let distinct = |album: bool| {
            rows.iter().filter(|r| matches!(r, Row::Album(_)) == album).map(|r| r.id()).collect::<HashSet<_>>().len()
        };
        let mut parts = vec![];
        if let Some(key) = keys.first() {
            let n = self.nodes.iter().filter(|n| matches!(n, Node::Group(g) if g.by == *key)).count();
            parts.push(count(n, key.as_str()));
        }
        let (albums, performances) = (distinct(true), distinct(false));
        if albums > 0 {
            parts.push(count(albums, if keys.is_empty() { "album" } else { "ungrouped album" }));
        }
        if performances > 0 || parts.is_empty() {
            parts.push(count(performances, "performance"));
        }
        parts.join(" · ")
    }

    /// The number of distinct indirect albums and performances shown.
    pub fn indirect(&self) -> usize {
        let lines = self.outline(&[], &[], |_| true);
        lines.iter().filter(|l| l.indirect()).filter_map(Line::entity).collect::<HashSet<_>>().len()
    }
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
    for entry in merged(nodes) {
        // A node that is no group by the level's key starts the keyless ones.
        while let Some((&key, rest)) = keys.split_first() {
            if matches!(&entry, Entry::Group(s) if s.by == key) {
                break;
            }
            out.push(line(Item::Divider(key), format!("no {}", key.as_str())));
            keys = rest;
        }
        match entry {
            Entry::Group(step) => {
                let mut inner = keys.get(1..).unwrap_or_default();
                let mut steps = vec![step];
                // A group whose only member is a group shares its header.
                loop {
                    let mut entries = merged(&steps.last().unwrap().groups[0].nodes);
                    match entries.pop() {
                        Some(Entry::Group(s)) if entries.is_empty() => {
                            inner = after(inner, s.by);
                            steps.push(s);
                        }
                        _ => break,
                    }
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
            Entry::Result(r) => out.push(line(Item::Result(r.clone()), row_key(&r.row).to_string())),
        }
    }
}

/// The only result among `nodes` if, under `within`, its row would say
/// nothing but its length and side performers. Only direct ones: "via
/// album" is something to say.
fn lone(nodes: &[Node], pills: &[Pill], within: &[Entity]) -> Option<ResultNode> {
    let [Node::Result(r)] = nodes else { return None };
    let Row::Performance(p) = &r.row else { return None };
    (r.via.is_empty() && Known::new(pills, within).credits(p).says_nothing()).then(|| r.clone())
}

/// `keys` after `key`, the key of a group among them.
fn after(keys: &[GroupKey], key: GroupKey) -> &[GroupKey] {
    keys.iter().position(|k| *k == key).map_or(keys, |i| &keys[i + 1..])
}

/// "composer=artist:…+artist:…".
fn step_id(s: &Step) -> String {
    let keys = s.keys().map(|e| e.pill().to_string()).collect::<Vec<_>>().join("+");
    format!("{}={keys}", s.by.as_str())
}

enum Entry<'a> {
    Group(Step),
    Result(&'a ResultNode),
}

/// The nodes of a level, with sibling artist groups of the same contents
/// merged into one step, where the first of them is.
fn merged(nodes: &[Node]) -> Vec<Entry<'_>> {
    let mut out: Vec<(Entry, Option<BTreeSet<EntityKey>>)> = vec![];
    for n in nodes {
        match n {
            Node::Group(g) if g.by.is_artist() => {
                let rows = Some(contents(&g.nodes));
                let same = out.iter_mut().find(|(e, r)| matches!(e, Entry::Group(s) if s.by == g.by) && *r == rows);
                match same {
                    Some((Entry::Group(s), _)) => s.groups.push(g.clone()),
                    _ => out.push((Entry::Group(Step { by: g.by, groups: vec![g.clone()] }), rows)),
                }
            }
            Node::Group(g) => out.push((Entry::Group(Step { by: g.by, groups: vec![g.clone()] }), None)),
            Node::Result(r) => out.push((Entry::Result(r), None)),
        }
    }
    out.into_iter().map(|(e, _)| e).collect()
}

/// The results in a subtree, by `row_key`.
fn contents(nodes: &[Node]) -> BTreeSet<EntityKey> {
    let mut out = BTreeSet::new();
    for n in nodes {
        match n {
            Node::Group(g) => out.extend(contents(&g.nodes)),
            Node::Result(r) => {
                out.insert(row_key(&r.row));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AlbumRow, Credit, PerformanceRow, Role, WorkRow};

    fn artist(name: &str) -> ArtistRef {
        ArtistRef { id: name.to_lowercase(), name: name.into() }
    }

    fn perf(id: &str, credits: &[(&str, Role)]) -> Node {
        let credits = credits.iter().map(|(n, role)| Credit { artist: artist(n), role: *role }).collect();
        let row = PerformanceRow { id: id.into(), work: "Song".into(), credits, year: Some(1969), length_ms: None, owned_on: vec![] };
        Node::Result(ResultNode { row: Row::Performance(row), via: vec![] })
    }

    fn group(by: GroupKey, key: Entity, nodes: Vec<Node>) -> Node {
        Node::Group(Group { by, key, indirect: false, matches: 1, nodes })
    }

    fn album(nodes: Vec<Node>) -> Node {
        let a = AlbumRow {
            id: "abbey".into(),
            title: "Abbey Road".into(),
            artist: "The Beatles".into(),
            artists: vec![artist("Beatles")],
            year: Some(1969),
            performances: 17,
            owned_via: None,
        };
        group(GroupKey::Album, Entity::Album(a), nodes)
    }

    fn work(nodes: Vec<Node>) -> Node {
        let w = WorkRow { id: "maxwell".into(), title: "Maxwell".into(), composers: vec![artist("Lennon"), artist("McCartney")] };
        group(GroupKey::Work, Entity::Work(w), nodes)
    }

    fn by(key: GroupKey, name: &str, nodes: Vec<Node>) -> Node {
        group(key, Entity::Artist(artist(name)), nodes)
    }

    const MAXWELL: &[(&str, Role)] = &[("Beatles", Role::Credited), ("Lennon", Role::Composer), ("McCartney", Role::Composer)];

    fn lines(nodes: Vec<Node>, keys: &[GroupKey]) -> Vec<Line> {
        Results { nodes, hidden: 0 }.outline(keys, &[], |_| true)
    }

    #[test]
    fn identical_artist_siblings_share_a_step_and_a_single_child_shares_the_header() {
        use GroupKey::*;
        let composer = |n| by(Composer, n, vec![perf("p", MAXWELL), perf("q", MAXWELL)]);
        let tree = vec![album(vec![work(vec![composer("Lennon"), composer("McCartney")])])];
        let lines = lines(tree, &[Album, Work, Composer]);
        assert_eq!(lines.len(), 3, "one header, two rows: {lines:#?}");
        let Item::Group(h) = &lines[0].item else { panic!() };
        assert_eq!(h.steps.iter().map(|s| s.groups.len()).collect::<Vec<_>>(), [1, 1, 2]);
        assert_eq!(lines[1].depth, 1);
        assert_eq!(lines[1].parent.as_deref(), Some(lines[0].path.as_str()));
        // The composers are the work's, so the header does not name them.
        let shown = h.shown(&Known::default());
        assert_eq!(shown.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Abbey Road", "Maxwell"]);
        assert_eq!(shown[1].by, "Lennon, McCartney");
    }

    #[test]
    fn siblings_with_different_contents_stay_apart() {
        use GroupKey::*;
        let tree = vec![by(Composer, "Lennon", vec![perf("a", MAXWELL)]), by(Composer, "McCartney", vec![perf("b", MAXWELL)])];
        assert_eq!(lines(tree, &[Composer]).len(), 4);
    }

    #[test]
    fn a_row_does_not_repeat_its_albums_credit_and_year() {
        use GroupKey::*;
        let lines = lines(vec![album(vec![perf("a", MAXWELL), perf("b", MAXWELL)])], &[Album]);
        let Item::Result(r) = &lines[1].item else { panic!() };
        let Row::Performance(p) = &r.row else { panic!() };
        let c = lines[1].known(&[]).credits(p);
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
            performances: 2,
            owned_via: None,
        };
        let known = Known::new(&[], &[Entity::Album(duo)]);
        let solo = PerformanceRow {
            id: "s".into(),
            work: "Scherzo".into(),
            credits: vec![Credit { artist: artist("Argerich"), role: Role::Soloist }, Credit { artist: artist("Chopin"), role: Role::Composer }],
            year: None,
            length_ms: None,
            owned_on: vec![],
        };
        assert_eq!(names(&known.credits(&solo).performers, ""), "Argerich");
        let mut both = solo.clone();
        both.credits.push(Credit { artist: artist("Freire"), role: Role::Soloist });
        assert!(known.credits(&both).performers.is_empty());
    }

    #[test]
    fn a_lone_row_that_would_say_nothing_shares_the_header() {
        use GroupKey::*;
        let side = [MAXWELL, &[("Martin", Role::Side)]].concat();
        let lines = lines(vec![work(vec![album(vec![by(Composer, "Lennon", vec![perf("a", &side)]), by(Composer, "McCartney", vec![perf("a", &side)])])])], &[Work, Album, Composer]);
        assert_eq!(lines.len(), 1, "{lines:#?}");
        let Item::Result(r) = &lines[0].item else { panic!() };
        let Row::Performance(p) = &r.row else { panic!() };
        let h = lines[0].heading.as_ref().expect("a heading");
        assert_eq!(h.steps.len(), 3);
        assert_eq!(lines[0].known(&[]).credits(p).side, 1);
        assert_eq!(lines[0].entity().map(|e| e.to_string()).as_deref(), Some("performance:a"));
        assert!(lines[0].is(&Pill::Album("abbey".into()).key()));
    }

    #[test]
    fn a_lone_row_that_says_something_stays() {
        use GroupKey::*;
        // Under its work alone, the row names the Beatles.
        let lines = lines(vec![work(vec![perf("a", MAXWELL)])], &[Work]);
        assert_eq!(lines.len(), 2);
        assert!(lines[1].heading.is_none());
    }
}
