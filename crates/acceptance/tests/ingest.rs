//! INGEST-SEARCH over HTTP: fetching the approved releases of a collection
//! and projecting them into its music database. Fetching needs a MusicBrainz mirror
//! (`MUSICBRAINZ_DATABASE_URL`); without one, its test passes without
//! testing anything.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acceptance::workspace_root;
use koechel::mbdata::Source;
use koechel::serve::{Databases, spawn};
use koechel_api::client::{Client, Error};
use koechel_api::{Entity, Node, Query};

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

#[test]
fn ingest_search_fetching_takes_the_approved_releases() {
    let Some(url) = std::env::var("MUSICBRAINZ_DATABASE_URL").ok().filter(|u| !u.is_empty()) else {
        eprintln!("no MusicBrainz mirror: not tested");
        return;
    };
    let approved = format!("releases:\n- mbid: {KAISER}\n  title: Kaiser\n  artist: Various\n  state: approved\n");
    let home = home("fetch", &approved);
    let client = serve(&home, Some(Source::Mirror(url)));
    let mut s = client.start_fetch().unwrap();
    for _ in 0..3000 {
        if !s.running {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        s = client.fetch_status().unwrap();
    }
    assert_eq!((s.running, &s.failure, s.releases), (false, &None, 1), "{s:?}");
    assert_eq!(albums(&client), 0, "the music database changes only by projecting");
    let p = client.project().unwrap();
    assert_eq!((p.releases, p.albums, p.unfetched), (1, 1, 0));
    assert_eq!(albums(&client), 1);
}
