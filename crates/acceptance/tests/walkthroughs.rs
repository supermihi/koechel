//! The stories (docs/stories/) as acceptance tests against the
//! `reference` test instance, through the HTTP API: every use case must be
//! fulfilled by the API (D27).
//!
//! Assert only what the story guarantees and what should survive
//! changes to the data and noise ("Rachmaninov is among the suggestions"),
//! never exact lists or formatting.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use koechel_api::client::Client;
use koechel_api::{Entity, Group, GroupKey, Node, RecordingRow, Pill, Query, Role, Sort, SortField, SortLevel, Suggestion};

const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";
const RACH_PC3: &str = "21b5596b-5b70-320c-bf3f-c7285f770783";
const RACH_PC2: &str = "aca4167a-b927-41f5-a839-99cf9ad476cc";
const RACH_PC4: &str = "42f2a0b3-16cf-4045-a8f5-843d1ba8f635";
/// 6 Romances, op. 38: no. 3 "Daisies".
const RACH_DAISIES: &str = "36918f17-c55b-35a1-947c-07bf28e17a54";
const PROKOFIEV_PC3: &str = "7598a5f7-825a-42ee-8641-3ed34fcf08fc";
const BEATLES: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";
const TCHAIKOVSKY: &str = "9ddd7abc-9e1b-471d-8031-583bc6bc8be9";
const WISLOCKI: &str = "661f4239-b745-4240-921b-10597af60519";
const CHOPIN: &str = "09ff1fe8-d61c-4b98-bb82-18487c74d7b7";
const CHOPIN_PC1: &str = "5f7ded0a-9869-38e5-a9fd-8612919f1a94";
const ARGERICH: &str = "3bb8b89e-5700-4d7a-aa0b-d48f8706831d";
const RACH_PRELUDES_OP23: &str = "820e42e0-a3ea-4d23-981b-16e20ccd87e9";
const RACH_PRELUDES_OP32: &str = "b1fc68bd-e444-40d7-b019-5623cce498dd";
const HARRISON: &str = "42a8f507-8412-4611-854f-926571049fa0";
const GEORGE_MARTIN: &str = "26fa8b67-6c7f-406c-ad64-a1d070092df2";
const PAUL_CHAMBERS: &str = "b6ff4fd0-03ae-41a6-942e-7de13124b970";
const LENNON: &str = "4d5447d7-c61c-4120-ba1b-d7f471d385b9";
const BILL_EVANS: &str = "8247a3f2-3a8e-4256-b322-6c57b03a4e36";
const NORMAN_JONES: &str = "17ee462b-d251-40f6-96dd-8605114e851a";
const MILES_DAVIS: &str = "561d854a-6a28-4aa7-8c99-323e6ce46c2a";
const COLTRANE: &str = "b625448e-bf4a-41c3-a421-72ad46cdb831";
/// Release group "Rachmaninoff 3 / Tchaikovsky 1" (Argerich, Philips).
const PHILIPS_ALBUM: &str = "a298c867-56c2-30d3-a7d8-3957db844a38";

/// Build the database from the committed extract and serve it, once per
/// test run.
fn client() -> Client {
    static URL: OnceLock<String> = OnceLock::new();
    Client::new(URL.get_or_init(|| acceptance::serve_reference("reference-test")))
}

fn query(pills: &[Pill]) -> Query {
    Query { pills: pills.to_vec(), ..Query::default() }
}

fn artist(id: &str) -> Pill {
    Pill::Artist(id.into())
}

fn work(id: &str) -> Pill {
    Pill::Work(id.into())
}

/// `q` with the search field's text set to `text`.
fn typed(q: &Query, text: &str) -> Query {
    Query { text: Some(text.into()), ..q.clone() }
}

fn suggestions(e: &Client, q: &Query, text: &str) -> Vec<Suggestion> {
    e.suggest(&typed(q, text)).unwrap()
}

fn suggested(e: &Client, q: &Query, text: &str) -> Vec<Pill> {
    suggestions(e, q, text).into_iter().map(|s| s.entity.pill()).collect()
}

/// The top level of the ungrouped results of `q`: recordings, and albums as
/// groups of their matching recordings (D53).
fn results(q: &Query) -> Vec<Node> {
    let nodes = client().results(q).unwrap().nodes;
    for n in &nodes {
        if let Node::Group(g) = n {
            assert_eq!(g.by, GroupKey::Album, "ungrouped, only albums are groups: {g:#?}");
        }
    }
    nodes
}

/// The ids of the top level of `q` (recordings and albums), in order.
fn ids(q: &Query) -> Vec<String> {
    results(q)
        .iter()
        .map(|n| match n {
            Node::Result(r) => r.row.id.clone(),
            Node::Group(g) => g.keys[0].pill().id().to_string(),
        })
        .collect()
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

/// The recordings among the direct or indirect results of `q` that are not
/// in an album.
fn recordings(q: &Query, direct: bool) -> Vec<RecordingRow> {
    results(q)
        .into_iter()
        .filter_map(|n| match n {
            Node::Result(r) if r.via.is_empty() == direct => Some(r.row),
            _ => None,
        })
        .collect()
}

/// The albums among the results of `q`.
fn album_groups(q: &Query) -> Vec<Group> {
    results(q).into_iter().filter_map(|n| if let Node::Group(g) = n { Some(g) } else { None }).collect()
}

/// The titles of the albums among the results of `q`.
fn albums(q: &Query) -> Vec<String> {
    album_groups(q).iter().map(|g| g.keys[0].name().to_string()).collect()
}

// --- WP-ALL -----------------------------------------------------------------

#[test]
fn wp_all_typing_rachma_suggests_rachmaninov() {
    let e = client();
    let s = suggested(&e, &query(&[]), "rachma");
    assert!(s.contains(&artist(RACHMANINOV)), "suggestions: {s:?}");
}

#[test]
fn wp_all_concerto_after_rachmaninov_pill_suggests_only_his_concertos() {
    let e = client();
    let s = suggested(&e, &query(&[artist(RACHMANINOV)]), "concerto");
    assert!(s.contains(&work(RACH_PC3)), "suggestions: {s:?}");
    assert!(s.contains(&work(RACH_PC2)), "suggestions: {s:?}");
    assert!(!s.contains(&work(PROKOFIEV_PC3)), "Prokofiev must be excluded by the pill: {s:?}");
}

#[test]
fn wp_all_work_suggestions_name_their_composer() {
    let e = client();
    let s = suggestions(&e, &query(&[]), "concerto");
    let pc3 = s.iter().find(|s| s.entity.pill() == work(RACH_PC3)).expect("Rach 3 suggested");
    assert!(matches!(&pc3.entity, Entity::Work(w) if w.composers.iter().any(|a| a.id == RACHMANINOV)), "{pc3:?}");
}

#[test]
fn wp_all_rach3_has_the_two_owned_recordings() {
    let rows = recordings(&query(&[artist(RACHMANINOV), work(RACH_PC3)]), true);
    assert_eq!(rows.len(), 2, "one row per recording: {rows:#?}");

    let find = |name: &str| {
        rows.iter()
            .find(|r| r.performers().iter().any(|p| p.name.contains(name)))
            .unwrap_or_else(|| panic!("no recording with {name}: {rows:#?}"))
    };
    let argerich = find("Argerich");
    assert_eq!(argerich.year, Some(1982));
    assert_eq!(argerich.owned_on.len(), 2, "owned on the Philips CD and the Klavier Kaiser box");
    assert!(argerich.performers().iter().any(|p| p.name.contains("Chailly")));
    assert!(argerich.composers().iter().any(|a| a.id == RACHMANINOV), "the row credits the composer: {argerich:#?}");
    assert!(argerich.performers().iter().all(|a| a.id != RACHMANINOV), "the composer does not perform: {argerich:#?}");

    let gilels = find("Gilels");
    assert_eq!(gilels.year, Some(1949));
    assert_eq!(gilels.owned_on.len(), 1);
    assert!(gilels.performers().iter().any(|p| p.name.contains("Kondrashin")));
}

#[test]
fn wp_all_argerich_has_three_movements_on_two_albums() {
    let e = client();
    let rows = recordings(&query(&[artist(RACHMANINOV), work(RACH_PC3)]), true);
    let argerich = rows
        .iter()
        .find(|r| r.performers().iter().any(|p| p.name.contains("Argerich")))
        .expect("Argerich row");
    assert_eq!((argerich.tracks, argerich.owned_on.len()), (3, 2), "the two albums, on the row: {argerich:#?}");
    let x = e.recording(&argerich.id).unwrap();
    assert_eq!(x.tracks.len(), 3, "each movement track once, however many copies: {x:#?}");
    for t in &x.tracks {
        assert!(
            !t.title.to_lowercase().contains("op. 30"),
            "movement titles do not repeat the concerto's name: {x:#?}"
        );
    }
}

// --- WP-ALL-FREE ------------------------------------------------------------

/// Rachmaninov recordings that are direct results.
fn rach_recordings(text: Option<&str>, pills: &[Pill]) -> Vec<String> {
    let mut all = vec![artist(RACHMANINOV)];
    all.extend_from_slice(pills);
    let q = Query { text: text.map(String::from), ..query(&all) };
    sorted(recordings(&q, true).into_iter().map(|p| p.id).collect())
}

#[test]
fn wp_all_free_concerto_finds_his_concertos_album_titles_only_indirectly() {
    let concerto = rach_recordings(Some("concerto"), &[]);
    let concertos = sorted([RACH_PC2, RACH_PC3, RACH_PC4].iter().flat_map(|w| rach_recordings(None, &[work(w)])).collect());
    assert!(!concertos.is_empty());
    assert_eq!(concerto, concertos, "the PC2, PC3 and PC4 recordings, nothing else");
    for preludes in [RACH_PRELUDES_OP23, RACH_PRELUDES_OP32] {
        let preludes = rach_recordings(None, &[work(preludes)]);
        assert!(!preludes.is_empty(), "the Richter preludes are owned");
        assert!(
            preludes.iter().all(|p| !concerto.contains(p)),
            "recordings matching by an album title are indirect (\"Piano Concerto no. 2 / 6 Préludes\")"
        );
    }
}

#[test]
fn wp_all_free_concerto_3_is_the_two_rach3_recordings() {
    let free = rach_recordings(Some("concerto 3"), &[]);
    assert_eq!(free.len(), 2);
    assert_eq!(free, rach_recordings(None, &[work(RACH_PC3)]), "the rows of WP-ALL step 7");
}

#[test]
fn wp_all_free_digit_words_match_whole_words_only() {
    // "3" is in PC3's "No. 3" and Daisies' "no. 3", not in "Op. 30" nor in PC2's "op. 18"; "30" is.
    let no_3 = sorted([RACH_PC3, RACH_DAISIES].iter().flat_map(|w| rach_recordings(None, &[work(w)])).collect());
    assert_eq!(rach_recordings(Some("3"), &[]), no_3);
    assert_eq!(rach_recordings(Some("30"), &[]), rach_recordings(None, &[work(RACH_PC3)]));
    assert!(rach_recordings(Some("0"), &[]).is_empty());
}

#[test]
fn wp_all_free_concerto_3_suggests_pc3_for_both_words() {
    let s = suggestions(&client(), &query(&[artist(RACHMANINOV)]), "concerto 3");
    let pc3 = s.iter().find(|s| s.entity.pill() == work(RACH_PC3)).expect("PC3 suggested");
    assert_eq!(pc3.remaining_text, "", "PC3 matches both words: {s:?}");
    assert!(s.iter().all(|x| x.entity.pill() != work(RACH_PC2)), "PC2 is not consistent with `3`: {s:?}");
}

#[test]
fn wp_all_free_names_of_parts_do_not_match() {
    assert!(rach_recordings(Some("concerto finale"), &[]).is_empty(), "movement III is titled \"Finale\"");
}

// --- WP-ONE -------------------------------------------------------------------

/// The Argerich Rach 3 recording (WP-ALL).
fn argerich_rach3() -> String {
    let rows = recordings(&query(&[artist(ARGERICH), work(RACH_PC3)]), true);
    assert_eq!(rows.len(), 1, "{rows:#?}");
    rows[0].id.clone()
}

#[test]
fn wp_one_each_word_matches_a_different_entity() {
    let q = typed(&Query::default(), "rach 3 arge");
    let recs: Vec<String> = recordings(&q, true).into_iter().map(|p| p.id).collect();
    assert_eq!(recs, [argerich_rach3()], "only Argerich's Rach 3, not Gilels's, not her Prokofiev or Tchaikovsky");
    assert!(ids(&q).iter().any(|id| id == PHILIPS_ALBUM), "the album crediting both with a \"3\" in its title");
}

#[test]
fn wp_one_picking_argerich_keeps_the_other_words() {
    let e = client();
    let s = suggestions(&e, &Query::default(), "rach 3 arge");
    let argerich = s.iter().find(|s| s.entity.pill() == artist(ARGERICH)).expect("Argerich suggested");
    assert_eq!(argerich.remaining_text, "rach 3");
    let free = client().results(&typed(&Query::default(), "rach 3 arge")).unwrap();
    let picked = client().results(&typed(&query(&[artist(ARGERICH)]), &argerich.remaining_text)).unwrap();
    assert_eq!(picked, free, "the same result list");
}

// --- Result list (docs/reference/ui.md) ----------------------------------------

#[test]
fn direct_results_come_first() {
    let q = typed(&Query::default(), "concerto 3 kondrashin");
    let indirect = |n: &Node| matches!(n, Node::Result(r) if !r.via.is_empty());
    let all = results(&q);
    assert!(all.iter().any(indirect) && all.iter().map(indirect).is_sorted(), "{all:#?}");
    let r = client().results(&q).unwrap();
    assert_eq!(r.counts.indirect as usize, all.iter().filter(|n| indirect(n)).count(), "{:#?}", r.counts);
}

/// The songs of `abbey` match only by their album's title, but inside it
/// that says nothing (D53).
#[test]
fn borrowing_from_the_enclosing_album_is_no_indirection() {
    for grouping in [vec![], vec![GroupKey::Album]] {
        let r = client().results(&Query { grouping, ..typed(&Query::default(), "abbey") }).unwrap();
        let [Node::Group(abbey)] = r.nodes.as_slice() else { panic!("one album: {:#?}", r.nodes) };
        assert!(!abbey.indirect && abbey.matches == 17 && leaves(abbey).len() == 17, "{abbey:#?}");
        assert!(leaves(abbey).iter().all(|r| r.via.is_empty()), "{abbey:#?}");
        assert_eq!(r.counts.indirect, 0);
    }
}

/// The groups of `q`, grouped by `keys`.
fn grouped(q: &Query, keys: &[GroupKey]) -> Vec<Group> {
    let nodes = client().results(&Query { grouping: keys.to_vec(), ..q.clone() }).unwrap().nodes;
    nodes.into_iter().filter_map(|n| if let Node::Group(g) = n { Some(g) } else { None }).collect()
}

/// The results directly in a group.
fn leaves(g: &Group) -> Vec<koechel_api::ResultNode> {
    g.nodes.iter().filter_map(|n| if let Node::Result(r) = n { Some(r.clone()) } else { None }).collect()
}

fn group<'a>(groups: &'a [Group], name: &str) -> &'a Group {
    groups.iter().find(|g| g.keys.iter().any(|k| k.name().contains(name))).unwrap_or_else(|| panic!("no group {name}: {groups:#?}"))
}

/// ENTITY-DETAILS: a group's length is the total of its recordings' lengths.
#[test]
fn a_group_has_the_total_length_of_its_recordings() {
    let groups = grouped(&query(&[artist(ARGERICH)]), &[GroupKey::Composer]);
    for g in groups.iter().filter(|g| g.by == GroupKey::Composer) {
        let mut rows = vec![];
        let mut stack: Vec<&Node> = g.nodes.iter().collect();
        while let Some(n) = stack.pop() {
            match n {
                Node::Result(r) => rows.push(r.row.length_ms),
                Node::Group(g) => stack.extend(g.nodes.iter()),
            }
        }
        let sum: i64 = rows.iter().flatten().sum();
        assert_eq!(g.length_ms.unwrap_or(0), sum, "{:?}", g.keys);
    }
}

// --- Subsumption (D41) -----------------------------------------------------------

#[test]
fn an_album_stands_for_its_songs_unless_a_word_singles_one_out() {
    let q = typed(&Query::default(), "beatles");
    assert!(albums(&q).contains(&"Abbey Road".to_string()));
    let songs: Vec<String> = recordings(&q, true).into_iter().map(|p| p.work).collect();
    assert_eq!(songs, ["Across the Universe"], "only the song not on a matching album");
    let octopus = typed(&Query::default(), "beatles octopus");
    assert!(recordings(&octopus, true).iter().any(|p| p.work.contains("Octopus")));
}

#[test]
fn concertos_are_listed_next_to_their_album() {
    let q = query(&[artist(ARGERICH)]);
    assert!(ids(&q).iter().any(|id| id == PHILIPS_ALBUM) && ids(&q).contains(&argerich_rach3()));
}

// --- ALB-ARTIST --------------------------------------------------------------------

#[test]
fn alb_artist_grouped_by_album_direct_ones_first() {
    let groups = grouped(&query(&[artist(ARGERICH)]), &[GroupKey::Album]);
    let philips = group(&groups, "Rachmaninoff 3");
    assert!(!philips.indirect && philips.matches == 2 && leaves(philips).len() == 2, "{philips:#?}");
    let kaiser = group(&groups, "Klavier Kaiser");
    let Entity::Album(row) = &kaiser.keys[0] else { panic!("{kaiser:#?}") };
    assert!(kaiser.indirect && kaiser.matches < row.recordings, "{kaiser:#?}");
    assert!(groups.iter().map(|g| g.indirect).is_sorted(), "{groups:#?}");
}

#[test]
fn an_album_may_match_without_any_of_its_recordings() {
    let q = query(&[artist(RACHMANINOV), artist(TCHAIKOVSKY)]);
    for groups in [grouped(&q, &[GroupKey::Album]), album_groups(&q)] {
        let philips = group(&groups, "Rachmaninoff 3");
        assert!(!philips.indirect && philips.matches == 0 && philips.nodes.is_empty(), "{philips:#?}");
    }
}

#[test]
fn results_within_an_album_are_in_track_order() {
    let groups = grouped(&query(&[artist(BEATLES)]), &[GroupKey::Album]);
    let abbey = group(&groups, "Abbey Road");
    assert_eq!(abbey.by, GroupKey::Album);
    let rows = leaves(abbey);
    let (first, last) = (&rows[0].row, &rows[rows.len() - 1].row);
    assert_eq!((first.work.as_str(), last.work.as_str()), ("Come Together", "Her Majesty"));
}

// --- GROUP-LEAN ----------------------------------------------------------------------

/// The recordings in a subtree.
fn recording_ids(nodes: &[Node]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for n in nodes {
        match n {
            Node::Group(g) => out.extend(recording_ids(&g.nodes)),
            Node::Result(r) => {
                out.insert(r.row.id.clone());
            }
        }
    }
    out
}

/// Sibling artist groups never have the same recordings, on any level.
fn assert_merged(nodes: &[Node]) {
    let groups: Vec<&Group> = nodes.iter().filter_map(|n| if let Node::Group(g) = n { Some(g) } else { None }).collect();
    for (i, a) in groups.iter().enumerate() {
        assert!(a.by.is_artist() || a.keys.len() == 1, "only artists share a group: {a:#?}");
        for b in &groups[i + 1..] {
            let same = a.by == b.by && a.by.is_artist() && recording_ids(&a.nodes) == recording_ids(&b.nodes);
            assert!(!same, "{a:#?}\n{b:#?}");
        }
        assert_merged(&a.nodes);
    }
}

#[test]
fn group_lean_artists_with_the_same_recordings_are_one_group() {
    let groups = grouped(&typed(&Query::default(), "maxwell"), &[GroupKey::Composer]);
    assert_eq!(groups.len(), 1, "{groups:#?}");
    let keys: Vec<Pill> = groups[0].keys.iter().map(Entity::pill).collect();
    assert!(keys.contains(&artist(LENNON)) && keys.len() == 2, "Lennon and McCartney: {keys:?}");
    use GroupKey::*;
    for (q, keys) in [
        (typed(&Query::default(), "abbey"), vec![Composer]),
        (typed(&Query::default(), "abbey"), vec![Album, Performer, Composer]),
        (query(&[artist(ARGERICH)]), vec![Composer, Performer]),
        (typed(&Query::default(), "concerto"), vec![Performer, Work]),
    ] {
        assert_merged(&client().results(&Query { grouping: keys, ..q }).unwrap().nodes);
    }
}

/// The albums that are groups in a subtree, by id.
fn album_ids(nodes: &[Node]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for n in nodes {
        if let Node::Group(g) = n {
            out.extend(g.keys.iter().filter(|k| matches!(k, Entity::Album(_))).map(|k| k.pill().id().to_string()));
            out.extend(album_ids(&g.nodes));
        }
    }
    out
}

/// The counts say what the tree holds, each entity once (D53).
#[test]
fn results_count_what_they_hold() {
    use GroupKey::*;
    for (q, keys) in [
        (Query::default(), vec![]),
        (typed(&Query::default(), "abbey"), vec![Composer, Work]),
        (query(&[artist(ARGERICH)]), vec![Album]),
        (typed(&Query::default(), "concerto 3 kondrashin"), vec![]),
    ] {
        let q = Query { grouping: keys.clone(), ..q.clone() };
        let r = client().results(&q).unwrap();
        let rows = r.rows();
        let distinct = |ids: &mut dyn Iterator<Item = &str>| ids.collect::<BTreeSet<_>>().len() as u32;
        assert_eq!(r.counts.albums as usize, album_ids(&r.nodes).len(), "{q:?}");
        assert_eq!(r.counts.recordings, distinct(&mut rows.iter().map(|p| p.id.as_str())), "{q:?}");
        assert_eq!(r.counts.composers, distinct(&mut rows.iter().flat_map(|p| p.composers()).map(|a| a.id.as_str())), "{q:?}");
        assert_eq!(r.counts.performers, distinct(&mut rows.iter().flat_map(|p| p.performers()).map(|a| a.id.as_str())), "{q:?}");
        assert!(r.counts.works > 0 && r.counts.works <= r.counts.recordings, "{q:?}");
    }
}

// --- ARTIST-COMPOSER -----------------------------------------------------------------

#[test]
fn artist_composer_grouped_by_composer() {
    let groups = grouped(&query(&[artist(ARGERICH)]), &[GroupKey::Composer]);
    for id in [RACHMANINOV, TCHAIKOVSKY, CHOPIN] {
        assert!(groups.iter().any(|g| g.keys.iter().any(|k| k.pill() == artist(id))), "{id}: {groups:#?}");
    }
}

#[test]
fn nested_groups_judge_albums_by_the_query() {
    let groups = grouped(&query(&[artist(ARGERICH)]), &[GroupKey::Composer, GroupKey::Album]);
    let rach = groups.iter().find(|g| g.keys.iter().any(|k| k.pill() == artist(RACHMANINOV))).expect("Rachmaninov");
    let inner: Vec<&Group> = rach.nodes.iter().filter_map(|n| if let Node::Group(g) = n { Some(g) } else { None }).collect();
    let philips = inner.iter().find(|g| g.keys[0].pill() == Pill::Album(PHILIPS_ALBUM.into())).expect("the album");
    assert!(!philips.indirect && philips.matches == 1, "{philips:#?}");
}

#[test]
fn performers_do_not_include_pills_or_mere_composers() {
    let groups = grouped(&query(&[artist(ARGERICH), work(RACH_PC3)]), &[GroupKey::Performer]);
    assert!(groups.iter().any(|g| g.keys.iter().any(|k| k.name().contains("Chailly"))), "{groups:#?}");
    assert!(groups.iter().flat_map(|g| &g.keys).all(|k| ![artist(ARGERICH), artist(RACHMANINOV)].contains(&k.pill())), "{groups:#?}");
}

#[test]
fn grouped_without_the_album_key_recordings_stand_for_their_albums() {
    let albums = |q: &Query, keys: &[GroupKey]| -> Vec<String> {
        album_ids(&client().results(&Query { grouping: keys.to_vec(), ..q.clone() }).unwrap().nodes).into_iter().collect()
    };
    assert!(albums(&query(&[artist(ARGERICH)]), &[GroupKey::Composer]).is_empty());
    let both = query(&[artist(RACHMANINOV), artist(TCHAIKOVSKY)]);
    assert_eq!(albums(&both, &[GroupKey::Composer]), [PHILIPS_ALBUM], "no recording matches both");
    let abbey = typed(&Query::default(), "abbey road");
    assert_eq!(albums(&abbey, &[GroupKey::Composer]).len(), 1, "its recordings are only indirect");
}

#[test]
fn results_without_a_composer_are_still_grouped_by_album() {
    let q = typed(&Query::default(), "beat happening");
    let nodes = client().results(&Query { grouping: vec![GroupKey::Composer, GroupKey::Album], ..q }).unwrap().nodes;
    assert!(nodes.iter().all(|n| matches!(n, Node::Group(_))), "{nodes:#?}");
    assert!(nodes.iter().any(|n| matches!(n, Node::Group(g) if g.keys[0].name() == "Beat Happening")), "{nodes:#?}");
}

// --- WORKS-COMPOSER --------------------------------------------------------------------

#[test]
fn works_composer_grouped_by_work_with_counts() {
    let groups = grouped(&query(&[artist(RACHMANINOV)]), &[GroupKey::Work]);
    let pc3 = groups.iter().find(|g| g.keys[0].pill() == work(RACH_PC3)).expect("PC3");
    assert_eq!((pc3.matches, leaves(pc3).len()), (2, 2), "{pc3:#?}");
}

// --- Matching (D15) -------------------------------------------------------------

/// The Préludes borrow the "Piano Concerto" of their album's title, which
/// they say outside that album.
#[test]
fn borrowing_results_name_the_album() {
    let q = typed(&query(&[artist(RACHMANINOV)]), "concerto");
    let groups = grouped(&q, &[GroupKey::Work]);
    let borrowing: Vec<_> = groups.iter().flat_map(leaves).filter(|r| !r.via.is_empty()).collect();
    assert_eq!(borrowing.len(), 2, "{groups:#?}");
    assert!(borrowing.iter().all(|r| r.via.iter().all(|a| a.title.contains("Concerto"))), "{borrowing:#?}");
    let by_album = grouped(&q, &[GroupKey::Album]);
    assert!(by_album.iter().flat_map(leaves).all(|r| r.via.is_empty()), "{by_album:#?}");
}

#[test]
fn words_may_match_a_song_and_its_album() {
    let q = typed(&Query::default(), "octopus abbey");
    let recs = recordings(&q, false);
    assert!(recs.len() == 1 && recs[0].work.contains("Octopus"), "{recs:#?}");
    assert!(albums(&q).is_empty(), "the album has no \"octopus\" of its own");
}

/// An album credit holds for some of its recordings, not for each.
#[test]
fn album_credits_do_not_match_its_recordings() {
    assert!(recordings(&query(&[artist(RACHMANINOV), artist(TCHAIKOVSKY)]), true).is_empty());
    let ids = ids(&query(&[artist(RACHMANINOV), artist(TCHAIKOVSKY)]));
    assert!(ids.iter().any(|id| id == PHILIPS_ALBUM), "but the album is a result: {ids:#?}");
}

// --- BOX-RESTRICT ----------------------------------------------------------------

#[test]
fn box_restrict_album_is_suggested_and_restricts() {
    let s = suggestions(&client(), &Query::default(), "klavier kaiser");
    let kaiser = s.iter().find(|s| matches!(&s.entity, Entity::Album(_))).expect("the box is suggested");
    let Entity::Album(row) = &kaiser.entity else { unreachable!() };
    let pill = kaiser.entity.pill();
    assert_eq!(albums(&query(std::slice::from_ref(&pill))), [row.title.clone()]);
    assert!(recordings(&query(std::slice::from_ref(&pill)), true).is_empty(), "the album stands for its contents");
    let groups = grouped(&typed(&query(std::slice::from_ref(&pill)), "concerto"), &[GroupKey::Album]);
    assert_eq!(groups.iter().map(|g| g.keys[0].name()).collect::<Vec<_>>(), [row.title.as_str()], "no other album is a group");
    let concertos = recordings(&typed(&query(std::slice::from_ref(&pill)), "concerto"), true);
    assert!(!concertos.is_empty() && concertos.len() < row.recordings as usize);
    assert!(concertos.iter().all(|p| p.owned_on.iter().any(|a| a.title == row.title)), "{concertos:#?}");
}

// --- POP-ALB ----------------------------------------------------------------

#[test]
fn pop_alb_typing_beat_suggests_the_beatles() {
    let e = client();
    let s = suggested(&e, &query(&[]), "beat");
    assert!(s.contains(&artist(BEATLES)), "suggestions: {s:?}");
}

#[test]
fn pop_alb_beatles_albums_each_once_without_compilations() {
    let titles = albums(&query(&[artist(BEATLES)]));
    for t in ["Abbey Road", "Revolver"] {
        assert_eq!(titles.iter().filter(|x| *x == t).count(), 1, "{t} exactly once: {titles:?}");
    }
    assert!(
        !titles.iter().any(|t| t.contains("Change Our World")),
        "a VA compilation with one Beatles track is not a direct result: {titles:?}"
    );
}

/// Abbey Road is a group of its 17 songs, grouped by album or not, and the
/// songs are plain recordings (D53).
#[test]
fn pop_alb_abbey_road_opens_to_its_songs() {
    let q = query(&[artist(BEATLES)]);
    let ungrouped = album_groups(&q);
    let by_album = grouped(&q, &[GroupKey::Album]);
    let ids = |g: &Group| -> Vec<String> {
        assert!(g.nodes.iter().all(|n| matches!(n, Node::Result(_))), "nothing but songs: {g:#?}");
        leaves(g).into_iter().map(|r| r.row.id).collect()
    };
    let songs = ids(group(&ungrouped, "Abbey Road"));
    assert_eq!(songs.len(), 17);
    assert_eq!(ids(group(&by_album, "Abbey Road")), songs, "the same, grouped by album");
    let Entity::Album(abbey) = &group(&ungrouped, "Abbey Road").keys[0] else { unreachable!() };
    let album = client().album(&abbey.id).unwrap();
    assert_eq!(album.recordings.iter().map(|p| p.id.clone()).collect::<Vec<_>>(), songs, "the album's recordings");
    let counts = client().results(&typed(&Query::default(), "abbey road")).unwrap().counts;
    assert_eq!((counts.albums, counts.recordings), (1, 17), "{counts:#?}");
}

// --- POP-SNG ----------------------------------------------------------------

#[test]
fn pop_sng_octopus_beatles_is_the_one_song() {
    let q = typed(&Query::default(), "octopus beatles");
    let nodes = results(&q);
    let [Node::Result(r)] = nodes.as_slice() else { panic!("one song, no album: {nodes:#?}") };
    assert!(r.via.is_empty() && r.row.work.contains("Octopus"), "{r:#?}");
    assert_eq!(r.row.tracks, 0, "a single track that is the whole song: no track list");
    assert!(r.row.owned_on.iter().any(|a| a.title == "Abbey Road"), "the album, on the row: {r:#?}");
}

// --- Main and side performers (D32) ------------------------------------------

/// The recording row whose work (or track name) is `name`, found by
/// typing it.
fn recording_named(name: &str) -> RecordingRow {
    let rows = recordings(&typed(&query(&[]), name), true);
    rows.into_iter().find(|r| r.work == name).unwrap_or_else(|| panic!("no recording {name}"))
}

fn roles_of(row: &RecordingRow, artist: &str) -> Vec<Role> {
    row.credits.iter().filter(|c| c.artist.id == artist).map(|c| c.role).collect()
}

#[test]
fn band_members_are_folded_into_the_credited_band() {
    let row = recording_named("Yellow Submarine");
    assert_eq!(row.performers().first().map(|a| a.id.as_str()), Some(BEATLES), "{row:#?}");
    assert!(roles_of(&row, HARRISON).is_empty(), "Harrison plays as a Beatle, not individually: {row:#?}");
}

#[test]
fn session_players_are_side_performers() {
    let row = recording_named("Eleanor Rigby");
    assert_eq!(roles_of(&row, NORMAN_JONES), [Role::Side], "{row:#?}");
    assert!(row.side_performers().iter().any(|a| a.id == NORMAN_JONES));
    assert!(row.performers().iter().all(|a| a.id != NORMAN_JONES));
}

#[test]
fn jazz_sidemen_stay_searchable_as_side_performers() {
    let row = recording_named("So What");
    assert_eq!(row.performers().first().map(|a| a.id.as_str()), Some(MILES_DAVIS), "{row:#?}");
    assert_eq!(roles_of(&row, COLTRANE), [Role::Side], "{row:#?}");
    let coltrane = row.side_performers().into_iter().find(|a| a.id == COLTRANE).unwrap();
    assert_eq!(row.instruments(coltrane, &[Role::Side]), ["tenor saxophone"], "a side performer's instrument: {row:#?}");
    let rows = recordings(&query(&[artist(COLTRANE)]), true);
    assert!(rows.iter().any(|r| r.id == row.id), "a side performer is still a pill: {rows:#?}");
}

#[test]
fn classical_main_performers_in_credit_order() {
    let rows = recordings(&query(&[work(RACH_PC3), artist(ARGERICH)]), true);
    let [row] = rows.as_slice() else { panic!("one Argerich Rach 3: {rows:#?}") };
    let performers = row.performers();
    assert_eq!(performers.first().map(|a| a.id.as_str()), Some(ARGERICH), "{row:#?}");
    assert_eq!(row.instruments(performers[0], &[Role::Soloist]), ["piano"], "a soloist's instrument: {row:#?}");
    assert!(performers.iter().any(|a| a.name.contains("Chailly")), "{row:#?}");
    assert!(row.side_performers().is_empty(), "{row:#?}");
}

// --- WORK-TITLE -------------------------------------------------------------

#[test]
fn work_title_a_classical_work_leads_with_its_composer() {
    let rows = recordings(&query(&[work(RACH_PC3), artist(ARGERICH)]), true);
    assert!(!rows.is_empty() && rows.iter().all(|r| r.composer_first), "{rows:#?}");
}

#[test]
fn work_title_a_song_leads_with_its_title() {
    assert!(!recording_named("Something").composer_first);
}

#[test]
fn work_title_a_composer_performing_with_their_band_leads_with_the_title() {
    assert!(!recording_named("Freddie Freeloader").composer_first);
}

#[test]
fn work_title_a_work_header_reads_like_its_rows() {
    let mut seen = BTreeSet::new();
    for g in grouped(&query(&[]), &[GroupKey::Work]) {
        let Entity::Work(w) = &g.keys[0] else { continue };
        for r in leaves(&g) {
            assert_eq!(r.row.composer_first, w.composer_first, "{w:#?}");
        }
        seen.insert(w.composer_first);
    }
    assert_eq!(seen.len(), 2, "both kinds are among the works");
}

// --- ENTITY-MENU ------------------------------------------------------------

#[test]
fn entity_menu_a_row_identifies_its_work() {
    let rows = recordings(&query(&[work(RACH_PC3), artist(ARGERICH)]), true);
    assert!(rows.iter().all(|r| r.work_id.as_deref() == Some(RACH_PC3)), "{rows:#?}");
}

#[test]
fn entity_menu_a_single_track_row_identifies_its_mb_recording() {
    assert!(recording_named("Something").mb_recording_id.is_some());
}

#[test]
fn entity_menu_tracks_identify_their_mb_recording_and_works() {
    let rows = recordings(&query(&[work(RACH_PC3), artist(ARGERICH)]), true);
    let detail = client().recording(&rows[0].id).unwrap();
    assert!(detail.summary.mb_recording_id.is_none(), "several tracks");
    for t in &detail.tracks {
        assert!(!t.mb_recording_id.is_empty() && !t.works.is_empty(), "{t:#?}");
    }
}

// --- SIDE-ARTIST ------------------------------------------------------------

#[test]
fn side_artist_side_only_artists_are_not_suggested() {
    for (text, id) in [("george martin", GEORGE_MARTIN), ("paul chambers", PAUL_CHAMBERS)] {
        assert!(!suggests(text, artist(id)), "{text}");
    }
}

#[test]
fn side_artist_artists_with_other_credits_in_the_collection_are_suggested() {
    for (text, id) in [("coltrane", COLTRANE), ("bill evans", BILL_EVANS)] {
        assert!(suggests(text, artist(id)), "{text}");
        let within = suggested(&client(), &query(&[artist(MILES_DAVIS)]), text);
        assert!(within.contains(&artist(id)), "{text}, with Miles Davis: {within:?}");
    }
}

#[test]
fn side_artist_side_only_artists_are_found_by_name() {
    let rows = recordings(&typed(&query(&[]), "so what paul chambers"), true);
    assert!(rows.iter().any(|r| r.work == "So What"), "{rows:#?}");
}

// --- ALIAS ------------------------------------------------------------------

fn suggests(text: &str, pill: Pill) -> bool {
    suggested(&client(), &query(&[]), text).contains(&pill)
}

#[test]
fn alias_any_spelling_of_tchaikovsky() {
    for t in ["tschaikowski", "tchaikovsky", "чайковский"] {
        assert!(suggests(t, artist(TCHAIKOVSKY)), "{t}");
    }
}

#[test]
fn alias_case_and_diacritics_never_matter() {
    assert!(suggests("wislocki", artist(WISLOCKI)), "ł → l");
    assert!(suggests("wisłocki", artist(WISLOCKI)));
    assert!(suggests("FRÉDÉRIC", artist(CHOPIN)));
}

#[test]
fn alias_german_and_english_work_names_words_in_any_order() {
    assert!(suggests("klavierkonzert e-moll", work(CHOPIN_PC1)));
    assert!(suggests("piano concerto e minor", work(CHOPIN_PC1)));
    // All typed words match the name together: listed first, replacing all
    // of them. The Rach 3 (D minor) may follow, matching only `minor`.
    let s = suggestions(&client(), &query(&[]), "piano concerto e minor");
    assert_eq!((s[0].entity.pill(), s[0].remaining_text.as_str()), (work(CHOPIN_PC1), ""), "{s:?}");
    assert!(s.iter().filter(|x| x.entity.pill() == work(RACH_PC3)).all(|x| x.remaining_text == "piano concerto e"), "{s:?}");
}

#[test]
fn alias_punctuation_only_suggests_nothing() {
    assert!(suggestions(&client(), &query(&[]), " - ").is_empty());
}

/// Whether known values are in order and unknown ones come after them.
fn in_order(values: &[Option<i64>], descending: bool) -> bool {
    let known: Vec<i64> = values.iter().map_while(|v| *v).collect();
    let ordered = if descending { known.is_sorted_by(|a, b| a >= b) } else { known.is_sorted() };
    ordered && values[known.len()..].iter().all(Option::is_none)
}

/// Each level is ordered as asked (WP-ARTIST): composers by number of
/// recordings, their recordings by year.
#[test]
fn explicit_order_sorts_each_level() {
    let sort = vec![
        Sort { level: SortLevel::Composer, by: SortField::Count, descending: true },
        Sort { level: SortLevel::Recording, by: SortField::Year, descending: false },
    ];
    let groups = grouped(&Query { sort, ..query(&[]) }, &[GroupKey::Composer]);
    assert!(groups.len() > 3, "{groups:#?}");
    let counts: Vec<Option<i64>> = groups.iter().map(|g| Some(g.matches.into())).collect();
    assert!(in_order(&counts, true), "{counts:?}");
    for g in &groups {
        let years: Vec<Option<i64>> = g.nodes.iter().filter_map(|n| if let Node::Result(r) = n { Some(r.row.year.map(i64::from)) } else { None }).collect();
        assert!(in_order(&years, false), "{years:?}");
    }
}

/// Ungrouped, albums are ordered among the recordings, by the total length
/// of their matching ones.
#[test]
fn ungrouped_order_mixes_albums_and_recordings() {
    let sort = vec![Sort { level: SortLevel::Recording, by: SortField::Length, descending: true }];
    let nodes = client().results(&Query { sort, ..query(&[]) }).unwrap().nodes;
    assert!(nodes.iter().any(|n| matches!(n, Node::Group(_))) && nodes.iter().any(|n| matches!(n, Node::Result(_))));
    let lengths: Vec<Option<i64>> = nodes
        .iter()
        .map(|n| match n {
            Node::Group(g) => g.length_ms,
            Node::Result(r) => r.row.length_ms,
        })
        .collect();
    assert!(in_order(&lengths, true), "{lengths:?}");
}

/// Indirect results come last in any order.
#[test]
fn indirect_results_come_last_in_any_order() {
    let indirect = |n: &Node| matches!(n, Node::Result(r) if !r.via.is_empty());
    for by in [SortField::Name, SortField::Track, SortField::Year, SortField::Length] {
        let sort = vec![Sort { level: SortLevel::Recording, by, descending: true }];
        let nodes = client().results(&Query { sort, ..typed(&Query::default(), "concerto 3 kondrashin") }).unwrap().nodes;
        assert!(nodes.iter().any(indirect) && nodes.iter().map(indirect).is_sorted(), "{by:?}: {nodes:#?}");
    }
}
