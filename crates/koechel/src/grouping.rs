//! Presentation of a query's matches (D41, D53): the tree of groups,
//! ranking, subsumption, merging (D53) and counts. None of it affects what
//! matches.

use std::collections::{BTreeMap, HashMap, HashSet};

use koechel_api::{
    AlbumRef, AlbumRow, ArtistRef, Counts, Entity, EntityKind, Group, GroupKey, Node, RecordingRow, Pill, Query, ResultNode, Results, Sort,
    SortField, SortLevel, WorkRow,
};

use crate::project::fold;

/// A place on an album, ordered as its tracklist: whether it is only on another
/// release than the tracklist's, then disc and track.
pub type Position = (bool, i32, i32);

/// A matching recording.
pub struct Recording {
    pub row: RecordingRow,
    /// Its root work.
    pub work: Option<WorkRow>,
    /// The albums that contain it.
    pub albums: Vec<String>,
    /// By album, where it starts on it.
    pub positions: HashMap<String, Position>,
    pub tracks: u32,
    /// The albums it borrows from.
    pub via: Vec<AlbumRef>,
}

/// What a query matches.
pub struct Matches {
    pub recordings: Vec<Recording>,
    /// The matching (direct) albums.
    pub albums: Vec<String>,
    /// The direct albums and all albums containing a matching recording.
    pub album_rows: HashMap<String, AlbumRow>,
}

pub fn build(m: &Matches, query: &Query) -> Results {
    let nodes = Tree::new(m, query).nodes();
    let counts = count(&nodes, m);
    Results { nodes, counts }
}

/// What the tree holds, each entity once.
fn count(nodes: &[Node], m: &Matches) -> Counts {
    #[derive(Default)]
    struct Seen<'a> {
        albums: HashSet<&'a str>,
        recordings: HashSet<&'a str>,
        indirect_albums: HashSet<&'a str>,
        indirect: HashSet<&'a str>,
    }
    fn walk<'a>(nodes: &'a [Node], seen: &mut Seen<'a>) {
        for n in nodes {
            match n {
                Node::Group(g) => {
                    for k in &g.keys {
                        if let Entity::Album(a) = k {
                            seen.albums.insert(&a.id);
                            if g.indirect {
                                seen.indirect_albums.insert(&a.id);
                            }
                        }
                    }
                    walk(&g.nodes, seen);
                }
                Node::Result(r) => {
                    seen.recordings.insert(&r.row.id);
                    if !r.via.is_empty() {
                        seen.indirect.insert(&r.row.id);
                    }
                }
            }
        }
    }
    let mut seen = Seen::default();
    walk(nodes, &mut seen);
    let (mut works, mut composers, mut performers) = (HashSet::new(), HashSet::new(), HashSet::new());
    for p in m.recordings.iter().filter(|p| seen.recordings.contains(p.row.id.as_str())) {
        works.extend(p.work.as_ref().map(|w| w.id.as_str()));
        composers.extend(p.row.composers().into_iter().map(|a| a.id.as_str()));
        performers.extend(p.row.performers().into_iter().map(|a| a.id.as_str()));
    }
    let n = |s: usize| s as u32;
    Counts {
        albums: n(seen.albums.len()),
        recordings: n(seen.recordings.len()),
        works: n(works.len()),
        composers: n(composers.len()),
        performers: n(performers.len()),
        indirect: n(seen.indirect_albums.len() + seen.indirect.len()),
    }
}

struct Tree<'a> {
    m: &'a Matches,
    query: &'a Query,
    direct: HashSet<&'a str>,
    /// The album pills; if there are any, only they are album keys.
    album_pills: HashSet<&'a str>,
    artist_pills: HashSet<&'a str>,
}

/// The results of one level: indices into the matches.
#[derive(Default)]
struct Items {
    recordings: Vec<usize>,
    albums: Vec<usize>,
}

impl<'a> Tree<'a> {
    fn new(m: &'a Matches, query: &'a Query) -> Self {
        let pills = |kind: EntityKind| query.pills.iter().filter(|p| p.kind() == kind).map(Pill::id).collect();
        Self {
            m,
            query,
            direct: m.albums.iter().map(String::as_str).collect(),
            album_pills: pills(EntityKind::Album),
            artist_pills: pills(EntityKind::Artist),
        }
    }

    /// The total length of recordings, as far as they have one.
    fn length(&self, recordings: &[usize]) -> Option<i64> {
        recordings.iter().filter_map(|i| self.m.recordings[*i].row.length_ms).reduce(|a, b| a + b)
    }

    /// The order of a level, unless it is its default, ascending, which is
    /// the order the tree is built in.
    fn sort(&self, level: SortLevel) -> Option<&'a Sort> {
        self.query.sort.iter().find(|s| s.level == level && (s.descending || s.by != SortField::default_for(level)))
    }

    fn nodes(&self) -> Vec<Node> {
        let mut items = Items { recordings: (0..self.m.recordings.len()).collect(), albums: (0..self.m.albums.len()).collect() };
        if self.query.grouping.is_empty() {
            let subsumed = self.subsumed();
            items.recordings.retain(|i| !subsumed.contains(i));
        } else {
            // Only the album key applies to albums. Elsewhere an album's
            // direct recordings stand for it; as a header, any does.
            let headers = self.query.grouping.contains(&GroupKey::Album);
            let listed = items.recordings.iter().map(|i| &self.m.recordings[*i]).filter(|p| headers || p.via.is_empty());
            let listed: HashSet<&String> = listed.flat_map(|p| &p.albums).collect();
            items.albums.retain(|i| !listed.contains(&self.m.albums[*i]));
        }
        self.level(&self.query.grouping, items, None)
    }

    /// The recordings that a matching album on which they are stands for:
    /// they are listed only in its group.
    fn subsumed(&self) -> HashSet<usize> {
        let mut matching: HashMap<&str, u32> = HashMap::new();
        for p in &self.m.recordings {
            for a in &p.albums {
                *matching.entry(a).or_default() += 1;
            }
        }
        let complete = |a: &str| matching.get(a).copied() == self.m.album_rows.get(a).map(|r| r.recordings);
        let stands_for = |p: &Recording, a: &str| {
            self.direct.contains(a)
                && (!p.via.is_empty() || self.album_pills.contains(a) || (p.tracks == 1 && complete(a)))
        };
        let recordings = self.m.recordings.iter().enumerate();
        recordings.filter(|(_, p)| p.albums.iter().any(|a| stands_for(p, a))).map(|(i, _)| i).collect()
    }

    /// The albums a recording is grouped under.
    fn album_keys(&self, p: &'a Recording) -> impl Iterator<Item = &'a String> {
        p.albums.iter().filter(|a| self.album_pills.is_empty() || self.album_pills.contains(a.as_str()))
    }

    fn recording_keys(&self, key: GroupKey, p: &'a Recording) -> Vec<Entity> {
        match key {
            GroupKey::Album => self.album_keys(p).map(|a| Entity::Album(self.m.album_rows[a].clone())).collect(),
            GroupKey::Work => p.work.iter().cloned().map(Entity::Work).collect(),
            GroupKey::Composer => p.row.composers().into_iter().cloned().map(Entity::Artist).collect(),
            GroupKey::Performer => {
                let mut artists: Vec<ArtistRef> = p.row.performers().into_iter().cloned().collect();
                artists.retain(|a| !self.artist_pills.contains(a.id.as_str()));
                artists.into_iter().map(Entity::Artist).collect()
            }
        }
    }

    /// Groups by the first of `keys`, then the results without it, by the other keys.
    /// `album` is the enclosing album group, if any.
    fn level(&self, keys: &[GroupKey], items: Items, album: Option<&str>) -> Vec<Node> {
        let Some((&key, rest)) = keys.split_first() else { return self.flat(items, album) };
        let mut groups: BTreeMap<String, (Entity, Items)> = BTreeMap::new();
        let mut keyless = Items::default();
        for i in items.recordings {
            let entities = self.recording_keys(key, &self.m.recordings[i]);
            if entities.is_empty() {
                keyless.recordings.push(i);
            }
            for e in entities {
                let (_, members) = groups.entry(e.pill().to_string()).or_insert_with(|| (e, Items::default()));
                members.recordings.push(i);
            }
        }
        // An album is the header of its group, not a member.
        if key == GroupKey::Album {
            for i in items.albums {
                let e = Entity::Album(self.m.album_rows[&self.m.albums[i]].clone());
                groups.entry(e.pill().to_string()).or_insert_with(|| (e, Items::default()));
            }
        } else {
            keyless.albums = items.albums;
        }
        let mut groups: Vec<(Group, Vec<usize>)> = groups
            .into_values()
            .map(|(entity, members)| {
                let mut recordings = members.recordings.clone();
                recordings.sort_unstable();
                let group = Group {
                    by: key,
                    indirect: matches!(&entity, Entity::Album(a) if !self.direct.contains(a.id.as_str())),
                    matches: members.recordings.len() as u32,
                    length_ms: self.length(&members.recordings),
                    nodes: self.level(rest, members, if let Entity::Album(a) = &entity { Some(&a.id) } else { album }),
                    keys: vec![entity],
                };
                (group, recordings)
            })
            .collect();
        groups.sort_by_cached_key(|(g, _)| (group_rank(g), sort_name(&g.keys[0])));
        if key.is_artist() {
            groups = merged(groups);
        }
        let mut nodes: Vec<Node> = groups.into_iter().map(|(g, _)| Node::Group(g)).collect();
        if let Some(s) = self.sort(key.into()) {
            sort_nodes(&mut nodes, s);
        }
        nodes.extend(self.level(rest, keyless, album));
        nodes
    }

    /// The results of a level that is not grouped (further): recordings,
    /// and albums as groups of their matching recordings. `album` is the
    /// enclosing album group, if any: borrowing from it makes no recording
    /// indirect.
    fn flat(&self, items: Items, album: Option<&str>) -> Vec<Node> {
        let via = |p: &Recording| -> Vec<AlbumRef> { p.via.iter().filter(|a| Some(a.id.as_str()) != album).cloned().collect() };
        let mut recordings: Vec<(&Recording, Vec<AlbumRef>)> = items.recordings.iter().map(|i| &self.m.recordings[*i]).map(|p| (p, via(p))).collect();
        recordings.sort_by_cached_key(|(p, via)| {
            let composers: Vec<String> = p.row.composers().into_iter().map(|a| a.name.clone()).collect();
            let position = album.and_then(|a| p.positions.get(a)).copied();
            (!via.is_empty(), position, composers, p.row.work.clone(), p.row.year, p.row.id.clone())
        });
        let mut albums: Vec<&String> = items.albums.iter().map(|i| &self.m.albums[*i]).collect();
        albums.sort_by_cached_key(|a| {
            let a = &self.m.album_rows[*a];
            (a.artist.clone(), a.year, a.title.clone())
        });
        let node = |(p, via): (&Recording, Vec<AlbumRef>)| Node::Result(ResultNode { row: p.row.clone(), via });
        let first_indirect = recordings.partition_point(|(_, via)| via.is_empty());
        let indirect = recordings.split_off(first_indirect);
        let albums = albums.into_iter().map(|a| Node::Group(self.album_group(a)));
        let mut nodes: Vec<Node> = recordings.into_iter().map(node).chain(albums).chain(indirect.into_iter().map(node)).collect();
        if let Some(s) = self.sort(SortLevel::Recording) {
            sort_nodes(&mut nodes, s);
        }
        nodes
    }

    /// A matching album where results are not grouped by album: a group of
    /// all its matching recordings.
    fn album_group(&self, album: &str) -> Group {
        let on = (0..self.m.recordings.len()).filter(|i| self.m.recordings[*i].albums.iter().any(|a| a == album));
        let items = Items { recordings: on.collect(), albums: vec![] };
        Group {
            by: GroupKey::Album,
            keys: vec![Entity::Album(self.m.album_rows[album].clone())],
            indirect: false,
            matches: items.recordings.len() as u32,
            length_ms: self.length(&items.recordings),
            nodes: self.flat(items, Some(album)),
        }
    }
}

/// Groups with the same recordings as one, with the keys of all, where the
/// first of them is (D53). Their subtrees are the same, as the recordings
/// are.
fn merged(groups: Vec<(Group, Vec<usize>)>) -> Vec<(Group, Vec<usize>)> {
    let mut out: Vec<(Group, Vec<usize>)> = vec![];
    for (g, recordings) in groups {
        match out.iter_mut().find(|(_, p)| *p == recordings) {
            Some((first, _)) => first.keys.extend(g.keys),
            None => out.push((g, recordings)),
        }
    }
    out
}

/// Lower is better: direct results, then albums that only contain direct ones
/// and borrowing recordings, then albums that only contain those. Other
/// groups rank by their best member.
fn group_rank(g: &Group) -> u8 {
    let best = g.nodes.iter().map(|n| match n {
        Node::Group(g) => group_rank(g),
        Node::Result(r) => u8::from(!r.via.is_empty()),
    });
    match &g.keys[0] {
        Entity::Album(_) if !g.indirect => 0,
        Entity::Album(_) => 1 + best.min().unwrap_or(0),
        Entity::Artist(_) | Entity::Work(_) => best.min().unwrap_or(0),
    }
}

fn sort_name(e: &Entity) -> (String, Option<i32>, String, String) {
    let year = match e {
        Entity::Album(a) => a.year,
        Entity::Artist(_) | Entity::Work(_) => None,
    };
    let by = match e {
        Entity::Artist(_) => String::new(),
        Entity::Work(w) => w.composers.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "),
        Entity::Album(a) => a.artist.clone(),
    };
    (by, year, e.name().to_string(), e.pill().to_string())
}

/// A part of what a node is ordered by.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Text(String),
    Number(i64),
}

/// What a node is ordered by; `None` if unknown. `index` is its place in
/// the default order.
fn value(node: &Node, by: SortField, index: usize) -> Option<Vec<Part>> {
    let text = |s: &str| Part::Text(fold(s));
    let names = |artists: Vec<&ArtistRef>| text(&artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "));
    let number = |n: i64| Some(vec![Part::Number(n)]);
    match (node, by) {
        (_, SortField::Track) => number(index as i64),
        (Node::Result(r), SortField::Name | SortField::Artist) => Some(vec![names(r.row.composers()), text(&r.row.work)]),
        (Node::Result(r), SortField::Year) => number(r.row.year?.into()),
        (Node::Result(r), SortField::Length) => number(r.row.length_ms?),
        (Node::Result(_), SortField::Count) => None,
        (Node::Group(g), SortField::Name | SortField::Artist) => Some(match (&g.keys[0], by) {
            (Entity::Album(a), SortField::Artist) => vec![text(&a.artist), Part::Number(a.year.unwrap_or(i32::MAX).into()), text(&a.title)],
            (Entity::Work(w), _) => vec![names(w.composers.iter().collect()), text(&w.title)],
            (e, _) => vec![text(e.name())],
        }),
        (Node::Group(g), SortField::Year) => match &g.keys[0] {
            Entity::Album(a) => number(a.year?.into()),
            Entity::Artist(_) | Entity::Work(_) => number(earliest(&g.nodes)?.into()),
        },
        (Node::Group(g), SortField::Length) => number(g.length_ms?),
        (Node::Group(g), SortField::Count) => number(g.matches.into()),
    }
}

/// Lower is better: a direct result or album, or a group by its best member.
fn rank(node: &Node) -> u8 {
    match node {
        Node::Group(g) => group_rank(g),
        Node::Result(r) => u8::from(!r.via.is_empty()),
    }
}

/// The earliest year of the recordings in a subtree.
fn earliest(nodes: &[Node]) -> Option<i32> {
    nodes
        .iter()
        .filter_map(|n| match n {
            Node::Group(g) => earliest(&g.nodes),
            Node::Result(r) => r.row.year,
        })
        .min()
}

/// Orders nodes that are in the default order by `s`: indirect ones after
/// direct ones, unknown values last in either direction, ties in the
/// default order (the sort is stable).
fn sort_nodes(nodes: &mut Vec<Node>, s: &Sort) {
    let mut keyed: Vec<(u8, Option<Vec<Part>>, Node)> = nodes.drain(..).enumerate().map(|(i, n)| (rank(&n), value(&n, s.by, i), n)).collect();
    keyed.sort_by(|(ra, a, _), (rb, b, _)| {
        ra.cmp(rb).then_with(|| match (a, b) {
            (Some(a), Some(b)) if s.descending => b.cmp(a),
            (Some(a), Some(b)) => a.cmp(b),
            _ => a.is_none().cmp(&b.is_none()),
        })
    });
    nodes.extend(keyed.into_iter().map(|(_, _, n)| n));
}
