//! INGEST-SEARCH over HTTP: adding releases of a collection to its music
//! database, which reads them from MusicBrainz and projects. Most tests read
//! the extract of the reference instance; the one reading the mirror
//! (`MUSICBRAINZ_DATABASE_URL`) passes without testing anything without one.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acceptance::workspace_root;
use koechel::serve::{Databases, spawn};
use koechel::subgraph::Source;
use koechel_api::client::{Client, Error};
use koechel_api::{AddStatus, Entity, Node, Query, ReleaseState};

const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";
/// A CD of 8 MB tracks.
const KAISER: &str = "2fa3eb84-31c2-4253-86ad-902c78c09501";

/// An empty home of its own, holding `collection.yaml`.
fn home(test: &str, collection: &str) -> PathBuf {
    let dir = workspace_root().join("target/instances/ingest-test").join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("collection.yaml"), collection).unwrap();
    dir
}

fn serve(home: &Path, subgraph: Option<Source>) -> Client {
    let dbs = Databases {
        db: Some(home.join("kv.sqlite")),
        collection: Some(home.join("collection.sqlite")),
        subgraph,
        ..Default::default()
    };
    Client::new(format!("http://{}", spawn(&dbs, "127.0.0.1:0".parse().unwrap()).unwrap()))
}

fn reference_extract() -> PathBuf {
    workspace_root().join("testdata/reference/extract")
}

/// A collection with `releases` in `state`.
fn collection(releases: &[String], state: &str) -> String {
    let yaml: String = releases.iter().map(|m| format!("- {{mbid: {m}, state: {state}}}\n")).collect();
    format!("releases:\n{yaml}")
}

fn albums(client: &Client) -> usize {
    let results = client.results(&Query::default()).unwrap();
    let album = |n: &Node| matches!(n, Node::Group(g) if matches!(g.keys[0], Entity::Album(_)));
    results.nodes.iter().filter(|n| album(n)).count()
}

#[test]
fn ingest_search_projecting_rebuilds_the_music_database_with_the_collections_settings() {
    let home = home("project", "");
    // Without added releases, it needs no MusicBrainz.
    let p = serve(&home, None).project().unwrap();
    assert_eq!((p.releases, p.albums, p.recordings), (0, 0, 0));

    let releases = reference_releases();
    fs::write(home.join("collection.yaml"), collection(&releases, "added")).unwrap();
    match serve(&home, None).project() {
        Err(Error::Api { status: 503, message }) => assert!(message.contains("needs a MusicBrainz mirror"), "{message}"),
        r => panic!("{r:?}"),
    }
    fs::write(home.join("settings.yaml"), "languages: [de]\n").unwrap();
    let client = serve(&home, Some(Source::Extract(reference_extract())));
    let p = client.project().unwrap();
    assert_eq!(p.releases, releases.len() as u64);
    assert!(p.albums > 0 && p.recordings > 0, "{p:?}");
    // The server that answered before answers from the new database.
    assert_eq!(albums(&client), p.albums as usize);
    assert_eq!(client.artist(RACHMANINOV).unwrap().name, "Sergei Rachmaninow");

    fs::write(home.join("settings.yaml"), "").unwrap();
    client.project().unwrap();
    assert_ne!(client.artist(RACHMANINOV).unwrap().name, "Sergei Rachmaninow");
}

fn wait_for_add(client: &Client) -> AddStatus {
    for _ in 0..3000 {
        let s = client.add_status().unwrap();
        if !s.running {
            return s;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("adding does not end");
}

/// The owned releases of the reference extract.
fn reference_releases() -> Vec<String> {
    let manifest = fs::read_to_string(reference_extract().join("manifest.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    manifest["owned_releases"].as_array().unwrap().iter().map(|r| r.as_str().unwrap().to_string()).collect()
}

#[test]
fn ingest_search_adding_projects_only_the_added_releases() {
    let releases = reference_releases();
    let home = home("add", &collection(&releases, "identified"));
    let client = serve(&home, Some(Source::Extract(reference_extract())));

    let added = client.add(&releases[..1]).unwrap();
    assert_eq!((added[0].state, added[0].searchable), (ReleaseState::Added, false));
    let s = wait_for_add(&client);
    assert_eq!(s.failure, None, "{s:?}");
    let p = s.projected.unwrap();
    assert_eq!((p.releases, p.albums), (1, 1));
    assert_eq!(albums(&client), 1);
    let all = client.releases().unwrap();
    assert!(all[0].searchable && all[1..].iter().all(|r| !r.searchable && r.state == ReleaseState::Identified));

    // Adding the others makes them searchable too.
    client.add(&releases[1..]).unwrap();
    assert_eq!(wait_for_add(&client).projected.unwrap().releases, releases.len() as u64);
    assert!(client.releases().unwrap().iter().all(|r| r.searchable));
}

#[test]
fn ingest_search_adding_reads_the_mirror() {
    let Some(url) = std::env::var("MUSICBRAINZ_DATABASE_URL").ok().filter(|u| !u.is_empty()) else {
        eprintln!("no MusicBrainz mirror: not tested");
        return;
    };
    let identified = format!("releases:\n- mbid: {KAISER}\n  state: identified\n");
    let home = home("fetch", &identified);
    let client = serve(&home, Some(Source::Mirror(url)));
    client.add(&[KAISER.into()]).unwrap();
    let s = wait_for_add(&client);
    assert_eq!(s.failure, None, "{s:?}");
    assert_eq!(s.projected.map(|p| (p.releases, p.albums)), Some((1, 1)));
    assert_eq!(albums(&client), 1);
}
