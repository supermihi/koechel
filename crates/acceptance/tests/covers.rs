//! COVER: album art (docs/stories/COVER.md), against the `reference` test instance.
//! The images themselves are not committed: the tests serve made-up ones.

use std::fs;

use acceptance::workspace_root;
use koechel_api::client::Client;
use koechel_api::{Entity, Node, Query};
use testdata::Instance;

/// A server on `reference` whose covers directory holds `files`.
fn serve(name: &str, files: &[(String, &[u8])]) -> String {
    let dir = workspace_root().join("target/instances").join(name);
    let covers = dir.join("covers");
    let _ = fs::remove_dir_all(&covers);
    fs::create_dir_all(&covers).unwrap();
    for (file, bytes) in files {
        fs::write(covers.join(file), bytes).unwrap();
    }
    let db = dir.join("kv.sqlite");
    Instance::new("reference").rebuild(&db).unwrap();
    let dbs = koechel::serve::Databases { db: Some(db), covers: Some(covers), ..Default::default() };
    format!("http://{}", koechel::serve::spawn(&dbs, "127.0.0.1:0".parse().unwrap()).unwrap())
}

#[test]
fn every_album_has_a_cover_also_without_one_of_the_owned_release() {
    let results = Client::new(serve("reference-covers-albums-test", &[])).results(&Query::default()).unwrap();
    let mut albums = 0;
    for n in &results.nodes {
        let Node::Group(g) = n else { continue };
        let Entity::Album(a) = &g.keys[0] else { continue };
        assert!(a.cover.is_some(), "{a:#?}");
        albums += 1;
    }
    assert!(albums > 0);
}

#[test]
fn a_recordings_albums_come_with_their_covers_earliest_first() {
    let c = Client::new(serve("reference-covers-rows-test", &[]));
    let results = c.results(&Query::default()).unwrap();
    let rows = results.rows();
    assert!(rows.iter().any(|r| r.owned_on.len() > 1), "a recording on several albums");
    for row in rows {
        let albums: Vec<_> = row.owned_on.iter().map(|a| c.album(&a.id).unwrap().summary).collect();
        for (r, a) in row.owned_on.iter().zip(&albums) {
            assert_eq!(r.cover, a.cover);
        }
        assert!(albums.is_sorted_by_key(|a| (a.year.is_none(), a.year)), "{albums:#?}");
    }
}

#[test]
fn images_are_served_by_id_and_size() {
    let url = serve("reference-covers-images-test", &[("42-250.jpg".into(), b"small"), ("42-500.jpg".into(), b"large")]);
    let get = |path: &str| match ureq::get(format!("{url}/api/covers/{path}")).call() {
        Ok(mut res) => {
            assert_eq!(res.headers()["content-type"], "image/jpeg");
            Ok(res.body_mut().read_to_vec().unwrap())
        }
        Err(ureq::Error::StatusCode(status)) => Err(status),
        Err(e) => panic!("{e}"),
    };
    assert_eq!(get("42"), Ok(b"small".to_vec()));
    assert_eq!(get("42?size=500"), Ok(b"large".to_vec()));
    assert_eq!(get("42?size=17"), Err(400));
    assert_eq!(get("43"), Err(404), "an image that was not downloaded");
}
