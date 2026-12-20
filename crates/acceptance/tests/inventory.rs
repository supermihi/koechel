//! INGEST-SCAN and INGEST-PARK over HTTP: each test has its own collection home and a
//! directory filled with the files of `testdata/audio`, whose tags are
//! - `plain.flac`: none
//! - `tagged.flac`: MB recording ID, CDDB disc ID
//! - `tagged.mp3`: MB recording ID (UFID), release ID, MB track ID
//! - `tagged.ogg`: MB recording ID, MB disc ID, and a malformed release ID
//! - `tagged.m4a`: MB recording ID

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acceptance::workspace_root;
use koechel::serve::{Databases, spawn};
use koechel_api::client::{Client, Error};
use koechel_api::{
    CoverageCounts, InventorySettings, InventorySettingsChange, ParkMark, ParkRequest, Root, ScanRequest, ScanStatus,
    UnparkRequest,
};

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
        s.set(&["music"]);
        s
    }

    fn path(&self, p: &str) -> String {
        self.dir.join(p).to_str().unwrap().to_string()
    }

    /// Roots named like their directory.
    fn set(&self, roots: &[&str]) {
        let roots: Vec<_> = roots.iter().map(|p| (Path::new(p).file_name().unwrap().to_str().unwrap(), *p)).collect();
        self.change(&roots, false).unwrap();
    }

    /// Set the roots (name, path in the test's directory).
    fn change(&self, roots: &[(&str, &str)], force: bool) -> Result<InventorySettings, Error> {
        let roots = roots.iter().map(|(name, p)| self.root(name, p)).collect();
        self.client.set_inventory_settings(&InventorySettingsChange { roots, force })
    }

    fn root(&self, name: &str, path: &str) -> Root {
        Root { name: name.into(), path: self.path(path) }
    }

    fn in_music(&self, paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| self.path(&format!("music/{p}"))).collect()
    }

    /// Returns the number of parks below.
    fn park(&self, paths: &[&str], clear_below: bool) -> u64 {
        let r = ParkRequest { paths: self.in_music(paths), note: None, clear_below };
        self.client.park(&r).unwrap().marks_below
    }

    fn unpark(&self, paths: &[&str], clear_below: bool) -> u64 {
        self.client.unpark(&UnparkRequest { paths: self.in_music(paths), clear_below }).unwrap().marks_below
    }

    /// (parked, all)
    fn parked_files(&self) -> (u64, u64) {
        let t = self.total(None);
        (t.parked, t.files)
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
    let dbs = Databases { collection: Some(dir.join("collection.sqlite")), ..Default::default() };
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
    let expected = CoverageCounts { files: 5, release_id: 1, mb_track_id: 1, mb_recording_id: 4, disc_id: 2, unidentified: 1, ..Default::default() };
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
    assert_eq!((t.files, t.mb_recording_id, t.disc_id, t.unidentified), (2, 2, 1, 0));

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
    assert_eq!((t.files, t.mb_recording_id, t.unreadable, t.unidentified), (3, 1, 2, 2));
}

#[test]
fn ingest_park_survives_scans_and_covers_later_files() {
    let mut s = Setup::new("park");
    s.put("tagged.flac", "a/1.flac");
    s.put("tagged.flac", "ab/2.flac");
    s.park(&["a"], false); // before the first scan
    s.scan();
    s.put("plain.flac", "a/new/3.flac");
    s.scan();
    assert_eq!(s.parked_files(), (2, 3));
    // The other counts are about what is not parked.
    let t = s.total(None);
    assert_eq!((t.mb_recording_id, t.unidentified), (1, 0));
    s.client = serve(&s.dir);
    assert_eq!(s.parked_files(), (2, 3));
    // Scanned all along, so no scan is needed now.
    s.unpark(&["a"], false);
    let t = s.total(None);
    assert_eq!((t.files, t.parked, t.mb_recording_id, t.unidentified), (3, 0, 2, 1));
    assert_eq!(s.client.parked().unwrap(), []);
}

#[test]
fn ingest_park_below_and_above() {
    let s = Setup::new("park-nested");
    for f in ["a/x/1.flac", "a/x/2.flac", "a/y/3.flac"] {
        s.put("plain.flac", f);
    }
    s.scan();
    s.park(&["a/x/1.flac"], false);
    assert_eq!(s.parked_files(), (1, 3));
    // The parks below stay, and are counted.
    assert_eq!(s.park(&["a"], false), 1);
    assert_eq!(s.parked_files(), (3, 3));
    // Nothing can be unparked inside a parked directory.
    let r = s.client.unpark(&UnparkRequest { paths: s.in_music(&["a/x"]), clear_below: false });
    assert!(matches!(r, Err(Error::Api { status: 400, .. })), "{r:?}");
    assert_eq!(s.unpark(&["a"], false), 1);
    assert_eq!(s.parked_files(), (1, 3));
    s.park(&["a"], false);
    assert_eq!(s.unpark(&["a"], true), 0);
    assert_eq!(s.parked_files(), (0, 3));
    assert_eq!(s.client.parked().unwrap(), []);
}

#[test]
fn ingest_decisions_outlive_the_database() {
    let s = Setup::new("decisions");
    s.put("tagged.flac", "a/1.flac");
    s.put("plain.flac", "b/2.flac");
    s.scan();
    s.park(&["a"], false);
    let (settings, marks) = (s.client.inventory_settings().unwrap(), s.client.parked().unwrap());
    for f in ["collection.sqlite", "collection.sqlite-wal", "collection.sqlite-shm"] {
        let _ = fs::remove_file(s.dir.join(f));
    }
    assert_eq!(s.client.inventory_settings().unwrap(), settings);
    assert_eq!(s.client.parked().unwrap(), marks);
    assert_eq!(counts(&s.scan()), (2, 0, 0, 0));
    assert_eq!(s.parked_files(), (1, 2));
}

#[test]
fn ingest_decisions_can_be_edited_by_hand() {
    let s = Setup::new("decisions-by-hand");
    fs::create_dir_all(s.dir.join("other")).unwrap();
    s.put("plain.flac", "a/1.flac");
    s.scan();
    let settings = format!("roots:\n  music: {}\n  more: {}\n", s.path("music"), s.path("other"));
    fs::write(s.dir.join("settings.yaml"), settings).unwrap();
    fs::write(s.dir.join("collection.yaml"), "park:\n- path: music/a\n  note: later\n").unwrap();
    assert_eq!(s.client.inventory_settings().unwrap().roots, [s.root("more", "other"), s.root("music", "music")]);
    assert_eq!(s.client.parked().unwrap(), [ParkMark { path: s.path("music/a"), note: Some("later".into()) }]);
    assert_eq!(s.parked_files(), (1, 1));
}

#[test]
fn ingest_park_outlives_the_file() {
    let s = Setup::new("park-vanished");
    s.put("plain.flac", "1.flac");
    s.put("plain.flac", "other.flac"); // an empty root would look unmounted
    s.scan();
    let note = Some("bad rip".to_string());
    let paths = vec![s.path("music/1.flac")];
    s.client.park(&ParkRequest { paths: paths.clone(), note: note.clone(), clear_below: false }).unwrap();
    fs::remove_file(s.dir.join("music/1.flac")).unwrap();
    s.scan();
    assert_eq!(s.client.parked().unwrap(), [ParkMark { path: paths[0].clone(), note }]);
    s.put("plain.flac", "1.flac");
    s.scan();
    assert_eq!(s.parked_files(), (1, 2));
    fs::remove_file(s.dir.join("music/1.flac")).unwrap();
    s.unpark(&["1.flac"], false);
    assert_eq!(s.client.parked().unwrap(), []);
}

#[test]
fn unfit_paths_are_not_parked() {
    let s = Setup::new("park-unfit");
    s.put("plain.flac", "a/1.flac");
    let good = s.path("music/a");
    for bad in [s.path("music/nowhere"), s.path("."), s.path("music/../music"), "music".to_string()] {
        let r = s.client.park(&ParkRequest { paths: vec![good.clone(), bad.clone()], ..Default::default() });
        assert!(matches!(r, Err(Error::Api { status: 400, .. })), "{bad}: {r:?}");
    }
    assert_eq!(s.client.parked().unwrap(), []);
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
    for roots in [
        vec![("music", "music"), ("a", "music/a")],
        vec![("nowhere", "nowhere")],
        vec![("file", "music/a/1.flac")],
        vec![("", "music")],
        vec![("a/b", "music")],
        vec![("music", "music"), ("music", "music/a")],
    ] {
        let r = s.change(&roots, true);
        assert!(matches!(r, Err(Error::Api { status: 400, .. })), "{roots:?}: {r:?}");
    }
    let relative = InventorySettingsChange { roots: vec![Root { name: "music".into(), path: "music".into() }], force: true };
    assert!(matches!(s.client.set_inventory_settings(&relative), Err(Error::Api { status: 400, .. })));
    assert_eq!(s.client.inventory_settings().unwrap(), before);
}

#[test]
fn ingest_root_moves_with_its_files_and_parks() {
    let s = Setup::new("root-move");
    s.put("tagged.flac", "a/1.flac");
    s.put("plain.flac", "b/2.flac");
    s.scan();
    s.park(&["a"], false);
    fs::rename(s.dir.join("music"), s.dir.join("moved")).unwrap();
    s.change(&[("music", "moved")], false).unwrap();
    // No scan needed: the files are known there.
    assert_eq!(s.parked_files(), (1, 2));
    assert_eq!(s.client.parked().unwrap().iter().map(|m| m.path.clone()).collect::<Vec<_>>(), [s.path("moved/a")]);
    assert_eq!(counts(&s.scan()), (0, 0, 0, 2));
}

#[test]
fn ingest_roots_can_swap_their_directories() {
    let s = Setup::new("root-swap");
    fs::create_dir_all(s.dir.join("other")).unwrap();
    s.put("plain.flac", "1.flac");
    s.change(&[("x", "music"), ("y", "other")], false).unwrap();
    s.scan();
    s.park(&["1.flac"], false);
    s.change(&[("x", "other"), ("y", "music")], false).unwrap();
    assert_eq!(s.client.parked().unwrap().iter().map(|m| m.path.clone()).collect::<Vec<_>>(), [s.path("other/1.flac")]);
}

#[test]
fn ingest_root_with_parks_is_removed_only_by_force() {
    let s = Setup::new("root-remove");
    fs::create_dir_all(s.dir.join("other")).unwrap();
    s.put("plain.flac", "a/1.flac");
    s.scan();
    s.park(&["a"], false);
    let before = s.client.inventory_settings().unwrap();
    let r = s.change(&[("other", "other")], false);
    assert!(matches!(r, Err(Error::Api { status: 409, .. })), "{r:?}");
    assert_eq!(s.client.inventory_settings().unwrap(), before);
    assert_eq!(s.parked_files(), (1, 1));

    s.change(&[("other", "other")], true).unwrap();
    assert_eq!(s.client.parked().unwrap(), []);
    // Added again, it starts afresh.
    s.set(&["music"]);
    assert_eq!(s.total(None).files, 0);
    assert_eq!(counts(&s.scan()), (1, 0, 0, 0));
    assert_eq!(s.parked_files(), (0, 1));
}

#[test]
fn ingest_root_without_parks_is_removed_freely() {
    let s = Setup::new("root-remove-free");
    s.put("plain.flac", "a/1.flac");
    s.scan();
    s.change(&[], false).unwrap();
    assert_eq!(s.client.inventory_settings().unwrap().roots, []);
}

#[test]
fn unchanged_root_need_not_be_available() {
    let s = Setup::new("root-unavailable");
    fs::create_dir_all(s.dir.join("other")).unwrap();
    fs::rename(s.dir.join("music"), s.dir.join("away")).unwrap();
    s.change(&[("music", "music"), ("other", "other")], false).unwrap();
}

#[test]
fn settings_expand_the_home_directory() {
    let s = Setup::new("settings-home");
    s.put("plain.flac", "a/1.flac");
    let home = std::env::var("HOME").unwrap();
    let music = s.path("music");
    // The server runs in this process, so its home is ours.
    let Ok(rel) = Path::new(&music).strip_prefix(&home) else { return }; // the workspace is elsewhere
    let change = |path: String| InventorySettingsChange { roots: vec![Root { name: "music".into(), path }], force: false };
    let tilde = change(format!("~/{}", rel.display()));
    assert_eq!(s.client.set_inventory_settings(&tilde).unwrap().roots, [s.root("music", "music")]);
    let other_user = change("~nobody/music".into());
    assert!(matches!(s.client.set_inventory_settings(&other_user), Err(Error::Api { status: 400, .. })));
}

#[test]
fn missing_databases_are_503() {
    let s = Setup::new("missing");
    assert!(matches!(s.client.results(&Default::default()), Err(Error::Api { status: 503, .. })));
    let c = Client::new(&*format!("http://{}", spawn(&Databases::default(), "127.0.0.1:0".parse().unwrap()).unwrap()));
    assert!(matches!(c.coverage(None), Err(Error::Api { status: 503, .. })));
    assert!(matches!(c.scan_status(), Err(Error::Api { status: 503, .. })));
}
