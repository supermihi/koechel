//! INGEST-SCAN over HTTP: each test has its own collection database and a
//! directory filled with the files of `testdata/audio`, whose tags are
//! - `plain.flac`: none
//! - `tagged.flac`: recording ID, CDDB disc ID
//! - `tagged.mp3`: recording ID (UFID), release ID, track ID
//! - `tagged.ogg`: recording ID, MB disc ID, and a malformed release ID
//! - `tagged.m4a`: recording ID

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acceptance::workspace_root;
use koechel::serve::{Databases, spawn};
use koechel_api::client::{Client, Error};
use koechel_api::{CoverageCounts, InventorySettings, ScanRequest, ScanStatus};

struct Setup {
    dir: PathBuf,
    client: Client,
}

impl Setup {
    /// An empty directory `music`, set as root, and a server.
    fn new(test: &str) -> Self {
        let dir = workspace_root().join("target/instances/inventory-test").join(test);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("music")).unwrap();
        let s = Self { client: serve(&dir), dir };
        s.set(&["music"], &[]);
        s
    }

    fn path(&self, p: &str) -> String {
        self.dir.join(p).to_str().unwrap().to_string()
    }

    fn set(&self, roots: &[&str], exclusions: &[&str]) {
        let all = |ps: &[&str]| ps.iter().map(|p| self.path(p)).collect();
        self.client.set_inventory_settings(&InventorySettings { roots: all(roots), exclusions: all(exclusions) }).unwrap();
    }

    /// Put a test file at `to`, relative to the root.
    fn put(&self, file: &str, to: &str) {
        let to = self.dir.join("music").join(to);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(workspace_root().join("testdata/audio").join(file), to).unwrap();
    }

    fn scan_with(&self, full: bool) -> ScanStatus {
        let mut s = self.client.start_scan(&ScanRequest { full }).unwrap();
        for _ in 0..1000 {
            if !s.running {
                return s;
            }
            std::thread::sleep(Duration::from_millis(10));
            s = self.client.scan_status().unwrap();
        }
        panic!("the scan does not end: {s:?}");
    }

    fn scan(&self) -> ScanStatus {
        let s = self.scan_with(false);
        assert_eq!(s.failure, None);
        s
    }

    fn total(&self, path: Option<&str>) -> CoverageCounts {
        self.client.coverage(path.map(|p| self.path(p)).as_deref()).unwrap().total
    }
}

fn serve(dir: &Path) -> Client {
    let dbs = Databases { db: None, collection: Some(dir.join("collection.sqlite")) };
    Client::new(format!("http://{}", spawn(&dbs, "127.0.0.1:0".parse().unwrap()).unwrap()))
}

/// (added, changed, removed, unchanged)
fn counts(s: &ScanStatus) -> (u64, u64, u64, u64) {
    (s.added, s.changed, s.removed, s.unchanged)
}

#[test]
fn ingest_scan_reports_identifications_per_directory() {
    let s = Setup::new("coverage");
    for (file, to) in [
        ("tagged.flac", "a/1.flac"),
        ("tagged.mp3", "a/cd/2.MP3"),
        ("tagged.ogg", "b/3.ogg"),
        ("tagged.m4a", "b/4.m4a"),
        ("plain.flac", "5.flac"),
        ("plain.flac", "cover.jpg"),
    ] {
        s.put(file, to);
    }
    assert_eq!(counts(&s.scan()), (5, 0, 0, 0));
    let expected = CoverageCounts { files: 5, release_id: 1, track_id: 1, recording_id: 4, disc_id: 2, unidentified: 1, ..Default::default() };
    assert_eq!(s.total(None), expected);

    let all = s.client.coverage(None).unwrap();
    assert_eq!(all.children.iter().map(|c| c.path.clone()).collect::<Vec<_>>(), [s.path("music")]);
    let root = s.client.coverage(Some(&s.path("music"))).unwrap();
    assert_eq!(
        root.children.iter().map(|c| (c.path.clone(), c.counts.files)).collect::<Vec<_>>(),
        [(s.path("music/a"), 2), (s.path("music/b"), 2)]
    );
    assert_eq!(root.children[0].counts, s.total(Some("music/a")));
    for p in ["music/nowhere", ".", "music/5.flac", "music/5.flac/x", "music/../music"] {
        assert!(matches!(s.client.coverage(Some(&s.path(p))), Err(Error::Api { status: 404, .. })), "{p}");
    }
}

#[test]
fn ingest_scan_finds_added_changed_and_removed_files() {
    let s = Setup::new("changes");
    s.put("tagged.flac", "1.flac");
    s.put("plain.flac", "2.flac");
    s.scan();
    assert_eq!(counts(&s.scan()), (0, 0, 0, 2));

    s.put("tagged.flac", "2.flac"); // now with tags
    fs::remove_file(s.dir.join("music/1.flac")).unwrap();
    s.put("tagged.mp3", "3.mp3");
    assert_eq!(counts(&s.scan()), (1, 1, 1, 0));
    let t = s.total(None);
    assert_eq!((t.files, t.recording_id, t.disc_id, t.unidentified), (2, 2, 1, 0));

    s.put("tagged.flac", "1.flac"); // back again
    assert_eq!(counts(&s.scan()), (1, 0, 0, 2));
    assert_eq!(counts(&s.scan_with(true)), (0, 0, 0, 3));
}

#[test]
fn ingest_scan_survives_a_restart_of_the_server() {
    let mut s = Setup::new("restart");
    s.put("tagged.flac", "1.flac");
    s.scan();
    let before = s.total(None);
    s.client = serve(&s.dir);
    assert_eq!(s.total(None), before);
    assert_eq!(counts(&s.scan()), (0, 0, 0, 1));
}

#[test]
fn ingest_scan_never_writes_to_audio_files() {
    let s = Setup::new("readonly");
    let files = ["tagged.flac", "tagged.mp3", "tagged.ogg", "tagged.m4a"];
    for f in files {
        s.put(f, f);
        let p = s.dir.join("music").join(f);
        fs::set_permissions(&p, fs::Permissions::from_mode(0o444)).unwrap();
    }
    let state = || files.map(|f| {
        let p = s.dir.join("music").join(f);
        (fs::read(&p).unwrap(), fs::metadata(&p).unwrap().modified().unwrap())
    });
    let before = state();
    s.scan();
    let after = s.scan_with(true);
    assert!(after.errors.is_empty(), "{after:?}");
    assert!(state() == before);
}

#[test]
fn ingest_scan_reports_unreadable_files_and_goes_on() {
    let s = Setup::new("unreadable");
    fs::write(s.dir.join("music/0.flac"), "not a FLAC file").unwrap();
    fs::write(s.dir.join("music/1.wma"), "unsupported").unwrap();
    s.put("tagged.flac", "2.flac");
    s.scan();
    let status = s.scan(); // also when not read again
    let paths: Vec<_> = status.errors.iter().map(|e| e.path.clone()).collect();
    assert_eq!(paths, [s.path("music/0.flac"), s.path("music/1.wma")]);
    assert!(status.errors.iter().all(|e| !e.message.is_empty()));
    let t = s.total(None);
    assert_eq!((t.files, t.recording_id, t.unreadable, t.unidentified), (3, 1, 2, 2));
}

#[test]
fn ingest_scan_leaves_out_excluded_directories() {
    let s = Setup::new("excluded");
    for to in ["a/1.flac", "b/2.flac", "bb/3.flac"] {
        s.put("tagged.flac", to);
    }
    s.set(&["music"], &["music/b"]);
    assert_eq!(s.scan().files, 2);
    assert_eq!(s.total(None).files, 2);
    // Known files are hidden, not forgotten.
    s.set(&["music"], &[]);
    s.scan();
    s.set(&["music"], &["music/b"]);
    assert_eq!(counts(&s.scan()), (0, 0, 0, 2));
    assert_eq!(s.total(None).files, 2);
    s.set(&["music"], &[]);
    assert_eq!(s.total(None).files, 3);
}

#[test]
fn unavailable_root_fails_and_keeps_its_files() {
    let s = Setup::new("unavailable");
    s.put("tagged.flac", "1.flac");
    s.scan();
    let (music, away) = (s.dir.join("music"), s.dir.join("away"));
    fs::rename(&music, &away).unwrap();
    assert!(s.scan_with(false).failure.is_some());
    fs::create_dir(&music).unwrap(); // a mount point
    assert!(s.scan_with(false).failure.is_some());
    assert_eq!(s.total(None).files, 1);
}

#[test]
fn unlistable_directory_keeps_its_files() {
    let s = Setup::new("unlistable");
    s.put("tagged.flac", "a/1.flac");
    s.put("tagged.flac", "b/2.flac");
    s.scan();
    let a = s.dir.join("music/a");
    fs::set_permissions(&a, fs::Permissions::from_mode(0o000)).unwrap();
    let as_root = fs::read_dir(&a).is_ok();
    let status = s.scan();
    fs::set_permissions(&a, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(status.removed, 0);
    assert!(as_root || status.errors.iter().any(|e| e.path == s.path("music/a")), "{status:?}");
    assert_eq!(s.total(None).files, 2);
}

#[test]
fn unfit_settings_are_rejected() {
    let s = Setup::new("settings");
    s.put("plain.flac", "a/1.flac");
    let before = s.client.inventory_settings().unwrap();
    for (roots, exclusions) in [
        (vec!["music", "music/a"], vec![]),
        (vec!["music/a"], vec!["music"]),
        (vec!["nowhere"], vec![]),
        (vec!["music/a/1.flac"], vec![]),
    ] {
        let all = |ps: &[&str]| ps.iter().map(|p| s.path(p)).collect::<Vec<_>>();
        let settings = InventorySettings { roots: all(&roots), exclusions: all(&exclusions) };
        let r = s.client.set_inventory_settings(&settings);
        assert!(matches!(r, Err(Error::Api { status: 400, .. })), "{settings:?}: {r:?}");
    }
    let relative = InventorySettings { roots: vec!["music".into()], exclusions: vec![] };
    assert!(matches!(s.client.set_inventory_settings(&relative), Err(Error::Api { status: 400, .. })));
    assert_eq!(s.client.inventory_settings().unwrap(), before);
}

#[test]
fn missing_databases_are_503() {
    let s = Setup::new("missing");
    assert!(matches!(s.client.results(&Default::default()), Err(Error::Api { status: 503, .. })));
    let c = Client::new(&*format!("http://{}", spawn(&Databases::default(), "127.0.0.1:0".parse().unwrap()).unwrap()));
    assert!(matches!(c.coverage(None), Err(Error::Api { status: 503, .. })));
    assert!(matches!(c.scan_status(), Err(Error::Api { status: 503, .. })));
}
