//! INGEST-SEARCH and INGEST-REFRESH over HTTP: adding releases of a
//! collection to its music database, which reads them from MusicBrainz and
//! projects, and syncing it when MusicBrainz has changed. Most tests read the
//! extract of the reference instance, or a copy that a test changes as the
//! mirror would; the one reading the mirror (`MUSICBRAINZ_DATABASE_URL`)
//! passes without testing anything without one.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acceptance::workspace_root;
use koechel::serve::{Databases, spawn};
use koechel::subgraph::Source;
use koechel_api::client::{Client, Error};
use koechel_api::{AddStatus, Entity, Node, Query, ReleaseState, SyncStatus};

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
    let p = serve(&home, None).project().unwrap().projected;
    assert_eq!((p.releases, p.albums, p.recordings), (0, 0, 0));

    let releases = reference_releases();
    fs::write(home.join("collection.yaml"), collection(&releases, "added")).unwrap();
    match serve(&home, None).project() {
        Err(Error::Api { status: 503, message }) => assert!(message.contains("needs a MusicBrainz mirror"), "{message}"),
        r => panic!("{r:?}"),
    }
    fs::write(home.join("settings.yaml"), "languages: [de]\n").unwrap();
    let client = serve(&home, Some(Source::Extract(reference_extract())));
    let p = client.project().unwrap().projected;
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

// INGEST-REFRESH ---------------------------------------------------------------

/// A copy of the reference extract in `home`, to change as the mirror would.
fn extract_copy(home: &Path) -> PathBuf {
    let to = home.join("extract");
    for entry in walk(&reference_extract()) {
        let target = to.join(entry.strip_prefix(reference_extract()).unwrap());
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(&entry, target).unwrap();
    }
    to
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .unwrap()
        .flat_map(|e| {
            let p = e.unwrap().path();
            if p.is_dir() { walk(&p) } else { vec![p] }
        })
        .collect()
}

/// Let the extract `dir` replicate: its sequence goes up by one, and `edit`
/// changes its entities.
fn replicate(dir: &Path, edit: impl FnOnce(&Path)) {
    let path = dir.join("manifest.json");
    let mut manifest: serde_json::Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    manifest["mb_replication_sequence"] = (manifest["mb_replication_sequence"].as_i64().unwrap() + 1).into();
    fs::write(&path, manifest.to_string()).unwrap();
    edit(dir);
}

/// Rename Rachmaninov's German alias in the extract `dir`.
fn rename_rachmaninov(dir: &Path, name: &str) {
    let path = dir.join(format!("artist/{RACHMANINOV}.json"));
    let mut artist: serde_json::Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    for alias in artist["aliases"].as_array_mut().unwrap() {
        if alias["locale"] == "de" {
            alias["name"] = name.into();
        }
    }
    fs::write(&path, artist.to_string()).unwrap();
}

fn wait_for_sync(client: &Client) -> SyncStatus {
    for _ in 0..3000 {
        let s = client.sync_status().unwrap();
        if !s.running {
            return s;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the sync does not end");
}

fn refused(r: Result<impl std::fmt::Debug, Error>) -> String {
    match r {
        Err(Error::Api { status: 409, message }) => message,
        r => panic!("{r:?}"),
    }
}

#[test]
fn ingest_refresh_adding_waits_for_a_sync_while_musicbrainz_has_changed() {
    let releases = reference_releases();
    let home = home("refresh-behind", &collection(&releases, "identified"));
    let extract = extract_copy(&home);
    let client = serve(&home, Some(Source::Extract(extract.clone())));
    // A music database without releases is never behind.
    replicate(&extract, |_| {});
    assert!(!client.sync_status().unwrap().behind);

    client.add(&releases[..1]).unwrap();
    assert_eq!(wait_for_add(&client).failure, None);
    let s = client.sync_status().unwrap();
    assert!(!s.behind && s.home.is_some() && s.home == s.mirror, "{s:?}");

    replicate(&extract, |_| {});
    let s = client.sync_status().unwrap();
    assert!(s.behind && s.home < s.mirror, "{s:?}");
    assert!(refused(client.add(&releases[1..2])).contains("MusicBrainz has changed"));
    assert_eq!(client.releases().unwrap()[1].state, ReleaseState::Identified);

    // Nothing of the collection changed: the sync is in use at once.
    client.sync().unwrap();
    let s = wait_for_sync(&client);
    assert!(s.failure.is_none() && s.pending.is_none() && !s.behind, "{s:?}");
    client.add(&releases[1..2]).unwrap();
    assert_eq!(wait_for_add(&client).projected.unwrap().releases, 2);
}

#[test]
fn ingest_refresh_a_sync_that_changes_the_collection_waits_for_acceptance() {
    let releases = reference_releases();
    let home = home("refresh-changes", &collection(&releases, "added"));
    fs::write(home.join("settings.yaml"), "languages: [de]\n").unwrap();
    let extract = extract_copy(&home);
    let client = serve(&home, Some(Source::Extract(extract.clone())));
    client.project().unwrap();

    replicate(&extract, |dir| rename_rachmaninov(dir, "Sergei Rachmaninow (neu)"));
    client.sync().unwrap();
    let pending = wait_for_sync(&client).pending.expect("pending");
    assert!(pending.from < pending.to, "{pending:?}");
    assert_eq!(pending.projected.releases, releases.len() as u64);
    assert!(pending.changes.iter().any(|c| c.table == "name" && c.added > 0), "{pending:?}");
    // Searching works on the old music database, and adding waits.
    assert_eq!(client.artist(RACHMANINOV).unwrap().name, "Sergei Rachmaninow");
    assert!(refused(client.add(&releases[..1])).contains("pending"));

    // The pending sync outlives the server.
    let client = serve(&home, Some(Source::Extract(extract.clone())));
    assert!(client.sync_status().unwrap().pending.is_some());
    let s = client.accept_sync().unwrap();
    assert!(s.pending.is_none() && !s.behind, "{s:?}");
    assert_eq!(client.artist(RACHMANINOV).unwrap().name, "Sergei Rachmaninow (neu)");
    assert!(refused(client.accept_sync()).contains("no sync is pending"));

    // Projecting while behind is a sync.
    replicate(&extract, |dir| rename_rachmaninov(dir, "Sergei Rachmaninow"));
    let o = client.project().unwrap();
    assert!(o.pending.is_some(), "{o:?}");
    assert_eq!(client.artist(RACHMANINOV).unwrap().name, "Sergei Rachmaninow (neu)");
    assert!(client.sync_status().unwrap().pending.is_some());
}
