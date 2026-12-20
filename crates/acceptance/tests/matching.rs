//! INGEST-FILE and INGEST-PARK over HTTP: matching against an extract of MB
//! (`testdata/matching/extract.json`, see `cargo testdata extract`). The audio
//! files are made by the tests: FLACs with the tags and the duration needed.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use acceptance::workspace_root;
use koechel::mbdata::Source;
use koechel::serve::{Databases, spawn};
use koechel_api::client::{Client, Error};
use koechel_api::{
    AddStatus, Amount, CandidateDetail, CandidateList, Evidence, InventorySettingsChange, MatchStatus, Root, ParkRequest, ProgressCounts, ReleaseState,
    Ground, ScanRequest, ScanStatus, Strength, UnparkRequest, UpdatePhase,
};
use serde_json::Value;

/// 8 MB tracks on one CD, on no other release of the extract.
const KAISER: &str = "2fa3eb84-31c2-4253-86ad-902c78c09501";
const KAISER_CDDB: &str = "7d118e08";
/// 6 MB tracks each, with the same MB recordings: two editions of an album.
const ARGERICH: [&str; 2] = ["01019eaf-8fcd-4379-909d-e680b7f06ec8", "139294f9-cf58-48d3-b4a1-dfe36fcc6dc4"];
/// 2 MB tracks each, with the same MB recordings, on CDs with different disc IDs.
const SILENT: [&str; 2] = ["0c11614e-97bd-4bec-8710-2d8e6debffaa", "0c55004c-213b-4583-b90e-993081519393"];
/// 7 MB tracks and 1 MB track on two CDs, each with a disc ID.
const LUDLOW: &str = "358523a3-8165-4988-a0d3-86a57cbcfd9a";
/// A CD with 2 MB tracks and a DVD with 4.
const TEAR: &str = "f74c6da7-9238-464a-8ba8-26077026c31f";

#[derive(Clone)]
struct MbTrack {
    id: String,
    mb_recording: String,
    disc: i64,
    position: i64,
    length_ms: u64,
}

/// What a file says about itself.
#[derive(Clone, Default)]
struct Tags {
    release: Option<String>,
    mb_track: Option<String>,
    mb_recording: Option<String>,
    cddb: Option<String>,
    position: Option<i64>,
    disc: Option<i64>,
    duration_ms: u64,
}

struct Setup {
    dir: PathBuf,
    client: Client,
    extract: Value,
}

fn extract_path() -> PathBuf {
    workspace_root().join("testdata/matching/extract.json")
}

impl Setup {
    fn new(test: &str) -> Self {
        let dir = workspace_root().join("target/instances/matching-test").join(test);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("music")).unwrap();
        let extract = serde_json::from_slice(&fs::read(extract_path()).unwrap()).unwrap();
        let s = Self { client: serve(&dir, true), dir, extract };
        let roots = vec![Root { name: "music".into(), path: s.path("") }];
        s.client.set_inventory_settings(&InventorySettingsChange { roots, force: false }).unwrap();
        s
    }

    fn path(&self, p: &str) -> String {
        self.dir.join("music").join(p).to_str().unwrap().trim_end_matches('/').to_string()
    }

    /// The audio MB tracks of a release.
    fn mb_tracks(&self, release: &str) -> Vec<MbTrack> {
        let mut details = self.extract["details"].as_object().unwrap().iter();
        let (id, details) = details.find(|(_, d)| d["mbid"] == release).unwrap();
        let of = |t: &Value| {
            let names = &details["mb_tracks"][t["id"].to_string()];
            MbTrack {
                id: names[0].as_str().unwrap().into(),
                mb_recording: names[1].as_str().unwrap().into(),
                disc: t["disc"].as_i64().unwrap(),
                position: t["position"].as_i64().unwrap(),
                length_ms: t["length_ms"].as_u64().unwrap_or(1000),
            }
        };
        self.extract["data"]["releases"][id].as_array().unwrap().iter().map(of).collect()
    }

    fn put(&self, to: &str, tags: &Tags) {
        let mut comments = vec![];
        let mut add = |key: &str, value: Option<String>| comments.extend(value.map(|v| format!("{key}={v}")));
        add("MUSICBRAINZ_ALBUMID", tags.release.clone());
        add("MUSICBRAINZ_RELEASETRACKID", tags.mb_track.clone());
        add("MUSICBRAINZ_TRACKID", tags.mb_recording.clone());
        add("CDDB", tags.cddb.clone());
        add("TRACKNUMBER", tags.position.map(|p| p.to_string()));
        add("DISCNUMBER", tags.disc.map(|p| p.to_string()));
        let to = self.dir.join("music").join(to);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(to, flac(&comments, tags.duration_ms)).unwrap();
    }

    /// Put all MB tracks of a release into `dir`, tagged by `tags`.
    fn put_release(&self, release: &str, dir: &str, tags: impl Fn(usize, &MbTrack) -> Tags) {
        for (i, t) in self.mb_tracks(release).iter().enumerate() {
            self.put(&format!("{dir}/{}-{}.flac", t.disc, t.position), &tags(i, t));
        }
    }

    fn scan(&self) {
        let s = self.scan_with_errors();
        assert_eq!((s.failure, s.errors), (None, vec![]));
    }

    fn scan_with_errors(&self) -> ScanStatus {
        let mut s = self.client.start_scan(&ScanRequest { full: true }).unwrap();
        while s.running {
            std::thread::sleep(Duration::from_millis(10));
            s = self.client.scan_status().unwrap();
        }
        s
    }

    fn wait_for_add(&self) -> AddStatus {
        for _ in 0..1000 {
            let s = self.client.add_status().unwrap();
            if !s.running {
                return s;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("adding does not end");
    }

    fn run_match(&self) -> MatchStatus {
        let mut s = self.client.start_match().unwrap();
        for _ in 0..1000 {
            if !s.running {
                assert_eq!(s.failure, None);
                return s;
            }
            std::thread::sleep(Duration::from_millis(10));
            s = self.client.match_status().unwrap();
        }
        panic!("the match does not end: {s:?}");
    }

    fn list(&self) -> CandidateList {
        self.client.candidates(&[], None).unwrap()
    }

    /// Scan and match; strength and releases of every candidate.
    fn matched(&self) -> Vec<(Strength, Vec<String>)> {
        self.scan();
        self.run_match();
        let releases = |c: CandidateDetail| c.editions.into_iter().map(|e| e.release_id).collect();
        self.list().candidates.iter().map(|c| (c.strength, releases(self.client.candidate(c.id).unwrap()))).collect()
    }

    fn only(&self) -> CandidateDetail {
        let l = self.list();
        assert_eq!(l.candidates.len(), 1, "{l:?}");
        self.client.candidate(l.candidates[0].id).unwrap()
    }
}

fn serve(dir: &Path, mb: bool) -> Client {
    let mb = mb.then(|| Source::Extract(extract_path()));
    let dbs = Databases { db: Some(dir.join("kv.sqlite")), collection: Some(dir.join("collection.sqlite")), mb, ..Default::default() };
    Client::new(format!("http://{}", spawn(&dbs, "127.0.0.1:0".parse().unwrap()).unwrap()))
}

/// The audio of `plain.flac`, pretending to be this long.
fn flac(comments: &[String], duration_ms: u64) -> Vec<u8> {
    let source = fs::read(workspace_root().join("testdata/audio/plain.flac")).unwrap();
    let size = |at: usize| u32::from_be_bytes([0, source[at + 1], source[at + 2], source[at + 3]]) as usize;
    let mut audio = 4;
    while source[audio] & 0x80 == 0 {
        audio += 4 + size(audio);
    }
    audio += 4 + size(audio);

    // STREAMINFO comes first; its 36 bits of sample count follow 20 of sample
    // rate and 8 of format.
    let mut info = source[8..42].to_vec();
    let rate = u64::from(info[10]) << 12 | u64::from(info[11]) << 4 | u64::from(info[12] >> 4);
    let samples = (duration_ms.max(1) * rate / 1000).to_be_bytes();
    info[13] = info[13] & 0xf0 | samples[3] & 0x0f;
    info[14..18].copy_from_slice(&samples[4..]);

    let mut tags = vec![0, 0, 0, 0];
    tags.extend((comments.len() as u32).to_le_bytes());
    for c in comments {
        tags.extend((c.len() as u32).to_le_bytes());
        tags.extend(c.as_bytes());
    }
    let mut out = b"fLaC\x00\x00\x00\x22".to_vec();
    out.extend(info);
    out.push(0x84);
    out.extend(&(tags.len() as u32).to_be_bytes()[1..]);
    out.extend(tags);
    out.extend(&source[audio..]);
    out
}

fn by_mb_recording(t: &MbTrack) -> Tags {
    Tags { mb_recording: Some(t.mb_recording.clone()), ..Tags::default() }
}

fn by_disc(t: &MbTrack, cddb: &str) -> Tags {
    Tags {
        cddb: Some(cddb.into()),
        position: Some(t.position),
        disc: Some(t.disc),
        duration_ms: t.length_ms,
        ..Tags::default()
    }
}

#[test]
fn ingest_file_release_id_maps_by_track_id() {
    let s = Setup::new("a");
    // The release ID decides, although the MB recordings fit another edition.
    s.put_release(ARGERICH[1], "x", |_, t| Tags {
        release: Some(ARGERICH[1].into()),
        mb_track: Some(t.id.clone()),
        mb_recording: Some(t.mb_recording.clone()),
        ..Tags::default()
    });
    let found = s.matched();
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].0, &found[0].1[0][..]), (Strength::Unique, ARGERICH[1]));
    let c = s.only();
    let mb_tracks = s.mb_tracks(ARGERICH[1]);
    assert_eq!(c.editions[0].mb_tracks.len(), mb_tracks.len());
    for (found, t) in c.editions[0].mb_tracks.iter().zip(mb_tracks) {
        assert_eq!((&found.mb_track_id, &found.mb_recording_id), (&t.id, &t.mb_recording));
        assert_eq!(found.file, s.path(&format!("x/{}-{}.flac", t.disc, t.position)));
        assert_eq!((found.evidence, found.conflict), (Evidence::MbTrack, false));
    }
    // The other edition is offered, after it; only the first is named by the files.
    assert_eq!(&c.editions[1].release_id[..], ARGERICH[0]);
    assert!(c.editions[0].grounds.starts_with(&[Ground::ReleaseId, Ground::MbTrackIds, Ground::MbRecordingIds]));
    assert!(!c.editions[1].grounds.contains(&Ground::ReleaseId) && c.editions[1].grounds.contains(&Ground::MbRecordingIds));
}

#[test]
fn ingest_file_disc_id_confirms_a_disc_by_duration() {
    let s = Setup::new("b");
    s.put_release(KAISER, "x", |_, t| Tags { duration_ms: t.length_ms + 2500, ..by_disc(t, KAISER_CDDB) });
    assert_eq!(s.matched(), [(Strength::Unique, vec![KAISER.to_string()])]);
    assert!(s.only().editions[0].mb_tracks.iter().all(|t| t.evidence == Evidence::Duration && !t.conflict));
    assert_eq!(s.only().editions[0].grounds, [Ground::DiscIds]);
    // Too far off.
    let t = &s.mb_tracks(KAISER)[0];
    s.put("x/1-1.flac", &Tags { duration_ms: t.length_ms + 4000, ..by_disc(t, KAISER_CDDB) });
    assert_eq!(s.matched(), []);
}

#[test]
fn ingest_file_disc_id_shows_conflicting_recordings() {
    let s = Setup::new("b-conflict");
    let other = s.mb_tracks(LUDLOW)[0].mb_recording.clone();
    s.put_release(KAISER, "x", |i, t| Tags {
        mb_recording: Some(if i == 0 { other.clone() } else { t.mb_recording.clone() }),
        ..by_disc(t, KAISER_CDDB)
    });
    assert_eq!(s.matched(), [(Strength::Unique, vec![KAISER.to_string()])]);
    let c = s.only();
    assert_eq!(c.summary.conflicts, 1);
    let first = &c.editions[0].mb_tracks[0];
    assert_eq!((first.evidence, first.conflict), (Evidence::Duration, true));
    assert_eq!(c.editions[0].mb_tracks[1].evidence, Evidence::MbRecording);
}

#[test]
fn ingest_file_disc_id_needs_every_disc() {
    let s = Setup::new("b-discs");
    let cddb = |disc: i64| {
        let discs = s.extract["data"]["discs"].as_object().unwrap();
        let mb_tracks = s.mb_tracks(LUDLOW).iter().filter(|t| t.disc == disc).count();
        discs.iter().find(|(d, m)| d.len() == 8 && m[0][1] == mb_tracks && s.tracks_of_medium(&m[0][0]) == LUDLOW).unwrap().0.clone()
    };
    let cddbs: BTreeMap<i64, String> = [1, 2].map(|d| (d, cddb(d))).into();
    for t in s.mb_tracks(LUDLOW).iter().filter(|t| t.disc == 1) {
        s.put(&format!("cd1/{}.flac", t.position), &by_disc(t, &cddbs[&1]));
    }
    assert_eq!(s.matched(), []);
    for t in s.mb_tracks(LUDLOW).iter().filter(|t| t.disc == 2) {
        s.put(&format!("elsewhere/{}.flac", t.position), &by_disc(t, &cddbs[&2]));
    }
    assert_eq!(s.matched(), [(Strength::Unique, vec![LUDLOW.to_string()])]);
    assert_eq!(s.only().summary.directories, 2);
}

impl Setup {
    /// The release with this medium.
    fn tracks_of_medium(&self, medium: &Value) -> String {
        let releases = self.extract["data"]["releases"].as_object().unwrap();
        let (id, _) = releases.iter().find(|(_, ts)| ts.as_array().unwrap().iter().any(|t| t["medium"] == *medium)).unwrap();
        self.extract["details"][id]["mbid"].as_str().unwrap().to_string()
    }
}

#[test]
fn ingest_file_recording_ids_joins_directories_but_not_small_releases() {
    let s = Setup::new("c");
    s.put_release(KAISER, "x", |_, t| by_mb_recording(t));
    fs::create_dir_all(s.dir.join("music/y")).unwrap();
    fs::rename(s.dir.join("music/x/1-1.flac"), s.dir.join("music/y/1-1.flac")).unwrap();
    assert_eq!(s.matched(), [(Strength::Unique, vec![KAISER.to_string()])]);
    assert_eq!(s.only().summary.directories, 2);
    // The root holds nothing else.
    assert_eq!(s.only().editions[0].grounds, [Ground::MbRecordingIds, Ground::OwnDirectory]);

    // Two MB tracks in a directory of other things are no evidence ...
    for t in s.mb_tracks(TEAR) {
        s.put(&format!("z/{}.flac", t.position), &by_mb_recording(&t));
    }
    s.put("z/other.flac", &Tags::default());
    assert_eq!(s.matched().len(), 1);
    // ... unless they are all there is in it. The DVD does not count.
    fs::remove_file(s.dir.join("music/z/other.flac")).unwrap();
    assert!(s.matched().contains(&(Strength::Unique, vec![TEAR.to_string()])));
    let tear = s.list().candidates.into_iter().find(|c| s.client.candidate(c.id).unwrap().editions[0].release_id == TEAR).unwrap();
    assert_eq!(s.client.candidate(tear.id).unwrap().editions[0].grounds, [Ground::MbRecordingIds, Ground::OwnDirectory]);
}

#[test]
fn ingest_file_incomplete_releases_are_no_candidates() {
    let s = Setup::new("incomplete");
    s.put_release(KAISER, "x", |_, t| Tags {
        release: Some(KAISER.into()),
        mb_recording: Some(t.mb_recording.clone()),
        ..by_disc(t, KAISER_CDDB)
    });
    fs::remove_file(s.dir.join("music/x/1-3.flac")).unwrap();
    assert_eq!(s.matched(), []);
}

#[test]
fn ingest_file_several_equal_editions_are_ambiguous() {
    let s = Setup::new("d");
    s.put_release(ARGERICH[0], "x", |_, t| by_mb_recording(t));
    s.put_release(SILENT[0], "y", |_, t| by_mb_recording(t));
    let found = s.matched();
    assert_eq!(found.len(), 2);
    for (strength, mut releases) in found {
        releases.sort();
        assert_eq!(strength, Strength::Ambiguous);
        assert!(releases == ARGERICH || releases == SILENT, "{releases:?}");
    }
    let l = s.client.candidates(&[Strength::Ambiguous], Some(&s.path("y"))).unwrap();
    assert_eq!(l.candidates.len(), 1);
    assert_eq!((l.candidates[0].editions, l.candidates[0].albums), (2, 1));
    assert!(s.client.candidates(&[Strength::Unique], None).unwrap().candidates.is_empty());
    // A page of them, and how many there are.
    let all = s.list();
    let page = s.client.candidates_page(&[], None, Some(1), 1).unwrap();
    assert_eq!((page.total, &page.candidates[..]), (2, &all.candidates[1..]));
}

#[test]
fn ingest_file_resolves_merged_and_counts_unknown_ids() {
    let s = Setup::new("merged");
    let ids = s.extract["data"]["mb_recording_ids"].as_object().unwrap();
    let merged = std::cell::Cell::new(0);
    s.put_release(KAISER, "x", |_, t| {
        let old = ids.iter().find(|(gid, id)| **gid != t.mb_recording && **id == ids[&t.mb_recording]);
        merged.set(merged.get() + usize::from(old.is_some()));
        Tags { mb_recording: Some(old.map_or(&t.mb_recording, |(g, _)| g).to_uppercase()), ..Tags::default() }
    });
    assert!(merged.get() > 0);
    s.put("y/unknown.flac", &Tags { mb_recording: Some("00000000-0000-4000-8000-000000000000".into()), ..Tags::default() });
    assert_eq!(s.matched(), [(Strength::Unique, vec![KAISER.to_string()])]);
    let status = s.client.match_status().unwrap();
    assert_eq!((status.unknown_ids, status.files, status.matched_files, status.candidates), (1, 9, 8, 1));
}

#[test]
fn ingest_park_hides_candidates() {
    let mut s = Setup::new("park");
    s.put_release(KAISER, "x", |_, t| by_mb_recording(t));
    s.put_release(LUDLOW, "y", |_, t| by_mb_recording(t));
    assert_eq!(s.matched().len(), 2);
    let id = s.client.candidates(&[], Some(&s.path("x"))).unwrap().candidates[0].id;
    let one = vec![s.path("x/1-1.flac")];
    s.client.park(&ParkRequest { paths: one.clone(), ..Default::default() }).unwrap();
    // At once, also after a restart.
    s.client = serve(&s.dir, true);
    let l = s.list();
    assert_eq!((l.candidates.len(), l.hidden, l.outdated), (1, 1, false));
    assert!(matches!(s.client.candidate(id), Err(Error::Api { status: 404, .. })));
    s.client.unpark(&UnparkRequest { paths: one.clone(), ..Default::default() }).unwrap();
    assert_eq!((s.list().candidates.len(), s.list().hidden, s.list().outdated), (2, 0, false));

    // A match leaves parked files out; afterwards, unparking needs another.
    s.client.park(&ParkRequest { paths: one.clone(), ..Default::default() }).unwrap();
    s.run_match();
    assert_eq!((s.list().candidates.len(), s.list().hidden, s.list().outdated), (1, 0, false));
    s.client.unpark(&UnparkRequest { paths: one, ..Default::default() }).unwrap();
    assert!(s.list().outdated);
    s.run_match();
    assert_eq!((s.list().candidates.len(), s.list().outdated), (2, false));
}

#[test]
fn ingest_file_candidates_follow_the_inventory() {
    let s = Setup::new("outdated");
    s.put_release(KAISER, "x", |_, t| by_mb_recording(t));
    s.put_release(LUDLOW, "y", |_, t| by_mb_recording(t));
    s.matched();
    fs::remove_file(s.dir.join("music/x/1-1.flac")).unwrap();
    s.scan();
    assert_eq!((s.list().candidates.len(), s.list().hidden), (1, 1));
    s.put("z/new.flac", &Tags::default());
    s.scan();
    assert!(s.list().outdated);
    s.run_match();
    assert_eq!((s.list().candidates.len(), s.list().hidden, s.list().outdated), (1, 0, false));
}

/// The parts of `c`, which must add up to `c.all`.
fn parts(c: &ProgressCounts) -> Vec<Amount> {
    let mut parts: Vec<Amount> = c.candidates.iter().map(|t| t.amount).collect();
    parts.extend([c.unproposed, c.parked, c.unreadable]);
    let mut sum = Amount::default();
    parts.iter().for_each(|p| sum.add(*p));
    assert_eq!(sum, c.all, "{c:?}");
    parts
}

fn files(c: &ProgressCounts) -> [u64; 5] {
    parts(c).iter().map(|a| a.files).collect::<Vec<_>>().try_into().unwrap()
}

#[test]
fn ingest_dash_progress_adds_up() {
    let s = Setup::new("progress");
    s.put_release(ARGERICH[1], "a", |_, t| Tags { release: Some(ARGERICH[1].into()), mb_track: Some(t.id.clone()), ..Tags::default() });
    s.put_release(KAISER, "b/disc", |_, t| by_disc(t, KAISER_CDDB));
    s.put("b/loose.flac", &Tags { duration_ms: 5000, ..Tags::default() });
    s.put("kids/song.flac", &Tags::default());
    fs::write(s.dir.join("music/bad.flac"), b"not audio").unwrap();
    s.client.park(&ParkRequest { paths: vec![s.path("kids")], ..Default::default() }).unwrap();
    assert_eq!(s.scan_with_errors().errors.len(), 1);

    // Before a match, nothing is proposed.
    let p = s.client.progress(None).unwrap();
    let (a, b) = (s.mb_tracks(ARGERICH[1]).len() as u64, s.mb_tracks(KAISER).len() as u64);
    assert_eq!(files(&p.total), [0, 0, a + b + 1, 1, 1]);
    assert!(p.outdated);

    s.run_match();
    let p = s.client.progress(None).unwrap();
    assert!(!p.outdated);
    //                           unique ambiguous unproposed parked unreadable
    assert_eq!(files(&p.total), [a + b, 0, 1, 1, 1]);
    let bytes: u64 = walk(&s.dir.join("music")).iter().map(|f| fs::metadata(f).unwrap().len()).sum();
    assert_eq!(p.total.all.bytes, bytes);
    let length: u64 = s.mb_tracks(KAISER).iter().map(|t| t.length_ms).sum();
    assert!(p.total.candidates[0].amount.duration_ms.abs_diff(length) < 1000); // ARGERICH's files are 1 ms each
    // The whole inventory has its root as only child.
    assert_eq!(p.children.len(), 1);
    assert_eq!((&p.children[0].path, &p.children[0].counts), (&s.path(""), &p.total));

    // A directory: its subdirectories, and the files directly in it.
    let root = s.client.progress(Some(&s.path(""))).unwrap();
    let paths: Vec<&str> = root.children.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, [s.path("a"), s.path("b"), s.path("kids")]);
    let mut sum = Amount::default();
    root.children.iter().for_each(|c| sum.add(c.counts.all));
    assert_eq!(sum.files + 1, root.total.all.files); // bad.flac
    let b_dir = s.client.progress(Some(&s.path("b"))).unwrap();
    assert_eq!(files(&b_dir.total), [b, 0, 1, 0, 0]);
    assert_eq!(files(&b_dir.children[0].counts), [b, 0, 0, 0, 0]);
    assert!(matches!(s.client.progress(Some(&s.path("nowhere"))), Err(Error::Api { status: 404, .. })));

    // A file that is gone hides its candidate; its other files are unproposed.
    fs::remove_file(s.dir.join("music/a/1-1.flac")).unwrap();
    s.scan_with_errors();
    assert_eq!(files(&s.client.progress(None).unwrap().total), [b, 0, a, 1, 1]);
}

/// All files below `dir`.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() { out.extend(walk(&p)) } else { out.push(p) }
    }
    out
}

#[test]
fn matching_without_musicbrainz_is_503() {
    let s = Setup::new("no-mb");
    let c = serve(&s.dir, false);
    assert!(matches!(c.start_match(), Err(Error::Api { status: 503, .. })));
    // Candidates can be viewed all the same.
    assert_eq!(c.candidates(&[], None).unwrap().candidates, []);
    let none = Client::new(format!("http://{}", spawn(&Databases::default(), "127.0.0.1:0".parse().unwrap()).unwrap()));
    assert!(matches!(none.candidates(&[], None), Err(Error::Api { status: 503, .. })));
}

#[test]
fn ingest_file_identifying_a_candidate_takes_its_files() {
    let s = Setup::new("identify");
    let by_track = |_: usize, t: &MbTrack| Tags {
        release: Some(ARGERICH[1].into()),
        mb_track: Some(t.id.clone()),
        ..Tags::default()
    };
    s.put_release(ARGERICH[1], "x", by_track);
    s.put_release(KAISER, "k", |_, t| by_mb_recording(t));
    s.scan();
    s.run_match();
    let of = |release: &str| {
        let ids = s.list().candidates.into_iter().map(|c| c.id);
        ids.into_iter().find(|id| s.client.candidate(*id).unwrap().editions[0].release_id == release).unwrap()
    };
    let argerich = of(ARGERICH[1]);
    fn status<T: std::fmt::Debug>(r: Result<T, Error>) -> u16 {
        match r {
            Err(Error::Api { status, .. }) => status,
            r => panic!("{r:?}"),
        }
    }
    assert_eq!(status(s.client.identify(argerich, KAISER)), 400, "not an edition of the candidate");

    let r = s.client.identify(argerich, ARGERICH[1]).unwrap();
    assert_eq!((&r.release_id[..], r.state, r.files), (ARGERICH[1], ReleaseState::Identified, 6));
    assert!(r.title.is_some() && r.artist.is_some(), "{r:?}");
    assert_eq!(s.client.releases().unwrap(), [r]);
    assert!(!s.client.releases().unwrap()[0].searchable);
    // Its files are in no candidate any more, nor matched again.
    let left = |s: &Setup| s.list().candidates.iter().map(|c| c.id).collect::<Vec<_>>();
    assert_eq!(left(&s), [of(KAISER)]);
    s.run_match();
    assert_eq!(left(&s), [of(KAISER)]);
    assert!(!s.list().outdated);
    let p = s.client.progress(None).unwrap().total;
    assert_eq!((p.identified.files, p.added.files, p.unproposed.files), (6, 0, 0));

    // A release is in the collection once.
    s.put_release(ARGERICH[1], "copy", by_track);
    s.scan();
    s.run_match();
    assert_eq!(status(s.client.identify(of(ARGERICH[1]), ARGERICH[1])), 409);

    assert_eq!(status(s.client.add(&[ARGERICH[1].into(), KAISER.into()])), 404, "not in the collection");
    assert_eq!(s.client.releases().unwrap()[0].state, ReleaseState::Identified, "all or none");
    let a = s.client.add(&[ARGERICH[1].into()]).unwrap();
    assert_eq!((a[0].state, a[0].searchable), (ReleaseState::Added, false));
    // Without a MusicBrainz mirror, it cannot be fetched, but stays added.
    let added = s.wait_for_add();
    assert!(added.failure.unwrap().contains("needs a MusicBrainz mirror"));
    assert_eq!(s.client.add(&[ARGERICH[1].into()]).unwrap(), a);
    let p = s.client.progress(None).unwrap().total;
    assert_eq!((p.identified.files, p.added.files), (0, 6));

    // Its name is not a decision: lost with the database, a match finds it again.
    for f in ["collection.sqlite", "collection.sqlite-wal", "collection.sqlite-shm"] {
        let _ = fs::remove_file(s.dir.join(f));
    }
    assert_eq!(s.client.releases().unwrap()[0].title, None);
    s.scan();
    s.run_match();
    assert_eq!(s.client.releases().unwrap(), a);

    // The decisions are in collection.yaml, the files relative to their root,
    // which cannot be removed without dropping them.
    let file = fs::read_to_string(s.dir.join("collection.yaml")).unwrap();
    assert!(file.contains("state: added") && file.contains("music/x/1-1.flac: "), "{file}");
    let removing = InventorySettingsChange { roots: vec![], force: false };
    let e = s.client.set_inventory_settings(&removing).unwrap_err();
    assert!(e.to_string().contains("1 release"), "{e}");
}

#[test]
fn ingest_scan_update_scans_then_matches() {
    let s = Setup::new("update");
    s.put_release(KAISER, "x", |_, t| by_mb_recording(t));
    let mut u = s.client.start_update(&ScanRequest::default()).unwrap();
    assert_eq!((u.running, u.phase, u.can_match), (true, Some(UpdatePhase::Scanning), true));
    assert!(matches!(s.client.start_update(&ScanRequest::default()), Err(Error::Api { status: 409, .. })));
    for _ in 0..1000 {
        if !u.running {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        u = s.client.update_status().unwrap();
    }
    assert_eq!((u.running, u.phase, u.scan.added, u.scan.failure), (false, None, 8, None));
    assert_eq!(u.matching.map(|m| (m.candidates, m.failure)), Some((1, None)));
    assert_eq!(s.list().total, 1);
    assert!(!s.list().outdated);

    // Without MusicBrainz, it only scans.
    let c = serve(&s.dir, false);
    let mut u = c.start_update(&ScanRequest::default()).unwrap();
    while u.running {
        std::thread::sleep(Duration::from_millis(10));
        u = c.update_status().unwrap();
    }
    assert_eq!((u.can_match, u.matching, u.scan.failure), (false, None, None));
}
