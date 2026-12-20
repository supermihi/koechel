//! The HTTP API (decisions D27) against the `reference` test instance: what is
//! specific to HTTP (error statuses) and the
//! committed OpenAPI spec (D27). The walkthroughs over HTTP are in
//! `walkthroughs.rs`.

use std::sync::OnceLock;

use acceptance::workspace_root;
use koechel_api::client::{Client, Error};
use koechel_api::{Entity, GroupKey, Node, Query, Sort, SortField, SortLevel};

const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";
const RACH_PC3: &str = "21b5596b-5b70-320c-bf3f-c7285f770783";

/// The base URL of one server on the `reference` instance, started once per test run.
fn url() -> &'static str {
    static URL: OnceLock<String> = OnceLock::new();
    URL.get_or_init(|| acceptance::serve_reference("reference-api-test"))
}

fn client() -> Client {
    Client::new(url())
}

/// With no query, everything matches: an album's group holds all its
/// recordings, as its endpoint does.
#[test]
fn entity_summary_equals_its_result_row() {
    let c = client();
    let results = c.results(&Query::default()).unwrap();
    for p in results.rows() {
        assert_eq!(&c.recording(&p.id).unwrap().summary, p);
    }
    for n in &results.nodes {
        let Node::Group(g) = n else { continue };
        let Entity::Album(a) = &g.keys[0] else { panic!("{g:#?}") };
        let detail = c.album(&a.id).unwrap();
        assert_eq!(&detail.summary, a);
        let rows: Vec<_> = g.nodes.iter().map(|n| if let Node::Result(r) = n { &r.row } else { panic!("{g:#?}") }).collect();
        assert_eq!(rows, detail.recordings.iter().collect::<Vec<_>>(), "{}", a.title);
    }
}

#[test]
fn unknown_entity_is_404_and_kinds_do_not_mix() {
    let c = client();
    let results = c.results(&Query::default()).unwrap();
    let album_id = results.nodes.iter().find_map(|n| if let Node::Group(g) = n { Some(g.keys[0].pill().id().to_string()) } else { None }).expect("an album");
    for result in [c.recording("no-such-id").map(|_| ()), c.recording(&album_id).map(|_| ())] {
        match result {
            Err(Error::Api { status: 404, message }) => assert!(message.contains("recording"), "{message}"),
            other => panic!("expected 404, got {other:?}"),
        }
    }
    for result in [c.artist(RACH_PC3).map(|_| ()), c.work(RACHMANINOV).map(|_| ())] {
        assert!(matches!(result, Err(Error::Api { status: 404, .. })), "{result:?}");
    }
}

#[test]
fn malformed_request_is_a_client_error_with_a_message() {
    let resp = ureq_post("/api/suggest", r#"{"pills": "x"}"#);
    assert!((400..500).contains(&resp.0), "status {}", resp.0);
    let body: serde_json::Value = serde_json::from_str(&resp.1).expect("JSON error body");
    assert!(body["error"].as_str().is_some_and(|m| !m.is_empty()), "{body}");
}

#[test]
fn repeated_group_key_is_rejected() {
    let q = Query { grouping: vec![GroupKey::Album, GroupKey::Work, GroupKey::Album], ..Query::default() };
    assert!(matches!(client().results(&q), Err(Error::Api { status: 400, .. })));
}

#[test]
fn repeated_sort_level_is_rejected() {
    let by = |by| Sort { level: SortLevel::Work, by, descending: false };
    let q = Query { sort: vec![by(SortField::Name), by(SortField::Year)], ..Query::default() };
    assert!(matches!(client().results(&q), Err(Error::Api { status: 400, .. })));
}

#[test]
fn committed_openapi_spec_is_current() {
    let path = workspace_root().join("crates/api/openapi.json");
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == koechel::serve::openapi_json(),
        "{} is stale: run `cargo kv openapi > crates/api/openapi.json`",
        path.display()
    );
}

#[test]
fn served_spec_is_the_generated_one() {
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut resp = agent.get(format!("{}/api/openapi.json", url())).call().unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let served: serde_json::Value = resp.body_mut().read_json().unwrap();
    let generated: serde_json::Value = serde_json::from_str(&koechel::serve::openapi_json()).unwrap();
    assert_eq!(served, generated);
}

/// Raw POST, bypassing the typed client: `(status, body)`.
fn ureq_post(path: &str, body: &str) -> (u16, String) {
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut resp = agent
        .post(format!("{}{path}", url()))
        .header("content-type", "application/json")
        .send(body)
        .unwrap();
    (resp.status().as_u16(), resp.body_mut().read_to_string().unwrap())
}

/// ENTITY-DETAILS: an artist and a work say what the collection holds of them.
#[test]
fn entity_details_artist_and_work() {
    use koechel_api::{ArtistKind, Role};
    let c = client();
    let artist = c.artist(RACHMANINOV).unwrap();
    assert_eq!(artist.kind, ArtistKind::Person);
    assert!(artist.roles.iter().any(|r| r.role == Role::Composer && r.recordings > 0), "{artist:?}");
    assert!(artist.roles.windows(2).all(|w| w[0].recordings >= w[1].recordings), "{artist:?}");

    let composer = artist.roles.iter().find(|r| r.role == Role::Composer).unwrap();
    assert!(composer.works > 0 && composer.works <= composer.recordings, "{artist:?}");
    assert!(composer.length_ms.is_some_and(|l| l > 0), "{artist:?}");

    let work = c.work(RACH_PC3).unwrap();
    assert!(work.length_ms.is_some_and(|l| l > 0), "{work:?}");
    assert!(work.composers.iter().any(|a| a.id == RACHMANINOV), "{work:?}");
    assert!(work.recordings > 0, "{work:?}");
    assert!(!work.parts.is_empty(), "{work:?}");
    let part = c.work(&work.parts[0].id).unwrap();
    assert!(part.parents.iter().any(|p| p.id == RACH_PC3), "{part:?}");
    assert!(!part.names.contains(&part.name), "{part:?}");
}

/// A server on a home without `kv.sqlite` starts on an empty collection,
/// and creates the database.
#[test]
fn ingest_search_a_missing_database_is_an_empty_collection() {
    let dir = workspace_root().join("target/instances/empty-home-api-test");
    let _ = std::fs::remove_dir_all(&dir);
    let db = dir.join("kv.sqlite");
    let dbs = koechel::serve::Databases { db: Some(db.clone()), ..Default::default() };
    let addr = koechel::serve::spawn(&dbs, "127.0.0.1:0".parse().unwrap()).unwrap();
    let results = Client::new(format!("http://{addr}")).results(&Query::default()).unwrap();
    assert!(results.nodes.is_empty(), "{results:#?}");
    assert!(db.exists());
}
