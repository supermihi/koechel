//! INGEST-SEARCH over HTTP: adding releases of a collection to its music
//! database, which fetches what is missing and projects. Fetching needs a
//! MusicBrainz mirror (`MUSICBRAINZ_DATABASE_URL`); without one, its test
//! passes without testing anything.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acceptance::workspace_root;
use koechel::mbdata::Source;
use koechel::serve::{Databases, spawn};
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

fn serve(home: &Path, mb: Option<Source>) -> Client {
    let dbs = Databases {
        db: Some(home.join("kv.sqlite")),
        collection: Some(home.join("collection.sqlite")),
        mb,
        ..Default::default()
    };
    Client::new(format!("http://{}", spawn(&dbs, "127.0.0.1:0".parse().unwrap()).unwrap()))
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        match e.file_type().unwrap().is_dir() {
            true => copy(&e.path(), &to.join(e.file_name())),
            false => drop(fs::copy(e.path(), to.join(e.file_name())).unwrap()),
        }
    }
}

fn albums(client: &Client) -> usize {
    let results = client.results(&Query::default()).unwrap();
    let album = |n: &Node| matches!(n, Node::Group(g) if matches!(g.keys[0], Entity::Album(_)));
    results.nodes.iter().filter(|n| album(n)).count()
}

#[test]
fn ingest_search_projecting_rebuilds_the_music_database_with_the_collections_settings() {
    let home = home("project", "settings:\n  languages: [de]\n");
    let client = serve(&home, None);
    match client.project() {
        Err(Error::Api { status: 409, message }) => assert!(message.contains("nothing is fetched"), "{message}"),
        r => panic!("{r:?}"),
    }
    copy(&workspace_root().join("testdata/reference/snapshot"), &home.join("snapshot"));
    let p = client.project().unwrap();
    assert!(p.releases > 0 && p.albums > 0 && p.recordings > 0, "{p:?}");
    assert_eq!(p.unfetched, 0);
    // The server that answered before answers from the new database.
    assert_eq!(albums(&client), p.albums as usize);
    assert_eq!(client.artist(RACHMANINOV).unwrap().name, "Sergei Rachmaninow");

    fs::write(home.join("collection.yaml"), "").unwrap();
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

/// The owned releases of the reference snapshot.
fn reference_releases() -> Vec<String> {
    let manifest = fs::read_to_string(workspace_root().join("testdata/reference/snapshot/manifest.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    manifest["owned_releases"].as_array().unwrap().iter().map(|r| r.as_str().unwrap().to_string()).collect()
}

#[test]
fn ingest_search_adding_projects_only_the_added_releases() {
    // All releases are fetched already, so no MusicBrainz is needed.
    let releases = reference_releases();
    let yaml: String = releases
        .iter()
        .map(|m| format!("- {{mbid: {m}, title: T, artist: A, state: identified, tracks: []}}\n"))
        .collect();
    let home = home("add", &format!("releases:\n{yaml}"));
    copy(&workspace_root().join("testdata/reference/snapshot"), &home.join("snapshot"));
    let client = serve(&home, None);

    let added = client.add(&releases[..1]).unwrap();
    assert_eq!((added[0].state, added[0].searchable), (ReleaseState::Added, false));
    let s = wait_for_add(&client);
    assert_eq!((&s.failure, s.fetched), (&None, 0), "{s:?}");
    let p = s.projected.unwrap();
    assert_eq!((p.releases, p.albums, p.unfetched), (1, 1, 0));
    assert_eq!(albums(&client), 1);
    let all = client.releases().unwrap();
    assert!(all[0].searchable && all[1..].iter().all(|r| !r.searchable && r.state == ReleaseState::Identified));

    // Adding the others makes them searchable too.
    client.add(&releases[1..]).unwrap();
    assert_eq!(wait_for_add(&client).projected.unwrap().releases, releases.len() as u64);
    assert!(client.releases().unwrap().iter().all(|r| r.searchable));
}

#[test]
fn ingest_search_adding_fetches_what_is_missing() {
    let Some(url) = std::env::var("MUSICBRAINZ_DATABASE_URL").ok().filter(|u| !u.is_empty()) else {
        eprintln!("no MusicBrainz mirror: not tested");
        return;
    };
    let identified = format!("releases:\n- mbid: {KAISER}\n  title: Kaiser\n  artist: Various\n  state: identified\n  tracks: []\n");
    let home = home("fetch", &identified);
    let client = serve(&home, Some(Source::Mirror(url)));
    client.add(&[KAISER.into()]).unwrap();
    let s = wait_for_add(&client);
    assert_eq!((&s.failure, s.fetched), (&None, 1), "{s:?}");
    assert_eq!(s.projected.map(|p| (p.releases, p.albums, p.unfetched)), Some((1, 1, 0)));
    assert_eq!(albums(&client), 1);
    // What is fetched is not fetched again.
    client.add(&[KAISER.into()]).unwrap();
    assert_eq!(wait_for_add(&client).fetched, 0);
}
