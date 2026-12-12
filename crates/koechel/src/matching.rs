//! Matching files to releases (D43, D50): [`candidates`] is a pure function of
//! the files and of MB's data. Reading and storing: `candidates.rs`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use koechel_api::{Evidence, Tier};

use crate::mbdata::{Data, Ids, Track};

/// How far a file's duration may be from its track's, to confirm it.
const TOLERANCE_MS: i64 = 3000;

/// Releases with fewer tracks need a directory that contains just them.
const MIN_JOINED_TRACKS: usize = 5;

/// A file with the IDs in its tags, in lower case except for MB disc IDs.
#[derive(Debug, Default, Clone)]
pub struct File {
    pub id: i64,
    pub dir: String,
    pub path: String,
    pub duration_ms: Option<i64>,
    pub position: Option<i32>,
    pub disc: Option<i32>,
    pub releases: BTreeSet<String>,
    pub tracks: BTreeSet<String>,
    pub recordings: BTreeSet<String>,
    pub discs: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct Mapped {
    pub track: Track,
    pub file: i64,
    pub evidence: Evidence,
    /// The file has recording IDs, but not that of the track.
    pub conflict: bool,
}

/// A release all of whose tracks have a file.
#[derive(Debug, Clone)]
pub struct Edition {
    pub release: i32,
    pub tier: Tier,
    pub tracks: Vec<Mapped>,
}

/// The releases that fit one set of files, best evidence first.
#[derive(Debug)]
pub struct Candidate {
    pub tier: Tier,
    pub editions: Vec<Edition>,
}

pub fn ids(files: &[File]) -> Ids {
    let mut ids = Ids::default();
    for f in files {
        ids.releases.extend(f.releases.iter().cloned());
        ids.tracks.extend(f.tracks.iter().cloned());
        ids.recordings.extend(f.recordings.iter().cloned());
        ids.discs.extend(f.discs.iter().cloned());
    }
    ids
}

struct Matcher<'a> {
    files: &'a [File],
    data: &'a Data,
    recordings: Vec<HashSet<i32>>,
    tracks: Vec<HashSet<i32>>,
    by_recording: HashMap<i32, Vec<usize>>,
    by_directory: HashMap<&'a str, Vec<usize>>,
}

pub fn candidates(files: &[File], data: &Data) -> Vec<Candidate> {
    let m = Matcher::new(files, data);
    let mut editions = m.by_ids();
    editions.extend(m.by_discs());
    editions.extend(m.by_recordings());
    group(editions)
}

impl<'a> Matcher<'a> {
    fn new(files: &'a [File], data: &'a Data) -> Self {
        let known = |of: &BTreeMap<String, i32>, ids: &BTreeSet<String>| ids.iter().filter_map(|i| of.get(i).copied()).collect();
        let recordings: Vec<HashSet<i32>> = files.iter().map(|f| known(&data.recording_ids, &f.recordings)).collect();
        let tracks = files.iter().map(|f| known(&data.track_ids, &f.tracks)).collect();
        let mut by_recording: HashMap<i32, Vec<usize>> = HashMap::new();
        for (i, rs) in recordings.iter().enumerate() {
            for r in rs {
                by_recording.entry(*r).or_default().push(i);
            }
        }
        // Every file is in all directories above it.
        let mut by_directory: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, f) in files.iter().enumerate() {
            let dirs = std::path::Path::new(&f.dir).ancestors().filter_map(|a| a.to_str());
            for d in dirs {
                by_directory.entry(d).or_default().push(i);
            }
        }
        Self { files, data, recordings, tracks, by_recording, by_directory }
    }

    /// Give each track a file of `pool` with its track or recording ID; with
    /// `durations`, otherwise one at its position with its duration. `None`
    /// unless every track gets one.
    fn assign(&self, tracks: &[Track], pool: &[usize], durations: bool) -> Option<Vec<Mapped>> {
        let mut free: BTreeSet<usize> = pool.iter().copied().collect();
        let mut out: Vec<Option<Mapped>> = vec![None; tracks.len()];
        // Directories contributing most of the release come first.
        let mut weight: HashMap<&str, usize> = HashMap::new();
        for i in &free {
            *weight.entry(&self.files[*i].dir).or_default() += 1;
        }
        let same_place = |f: &File, t: &Track| (f.position != Some(t.position), f.disc.is_some_and(|d| d != t.disc));
        let best = |candidates: Vec<usize>, t: &Track| {
            candidates.into_iter().min_by_key(|i| {
                let f = &self.files[*i];
                (std::cmp::Reverse(weight[f.dir.as_str()]), same_place(f, t), &f.path)
            })
        };
        let steps: &[Evidence] = match durations {
            true => &[Evidence::Track, Evidence::Recording, Evidence::Duration],
            false => &[Evidence::Track, Evidence::Recording],
        };
        for evidence in steps.iter().copied() {
            // Exact positions first, so that a recording which occurs twice
            // takes the right file each time.
            for exact in [true, false] {
                for (t, slot) in tracks.iter().zip(&mut out) {
                    if slot.is_some() {
                        continue;
                    }
                    let fits = |i: &usize| {
                        let f = &self.files[*i];
                        let there = same_place(f, t) == (false, false);
                        (there || !exact)
                            && match evidence {
                                Evidence::Track => self.tracks[*i].contains(&t.id),
                                Evidence::Recording => self.recordings[*i].contains(&t.recording),
                                Evidence::Duration => {
                                    there && matches!((f.duration_ms, t.length_ms),
                                        (Some(f), Some(t)) if (f - i64::from(t)).abs() <= TOLERANCE_MS)
                                }
                            }
                    };
                    if let Some(i) = best(free.iter().copied().filter(fits).collect(), t) {
                        free.remove(&i);
                        let conflict = !self.recordings[i].is_empty() && !self.recordings[i].contains(&t.recording);
                        *slot = Some(Mapped { track: *t, file: self.files[i].id, evidence, conflict });
                    }
                }
            }
        }
        out.into_iter().collect()
    }

    /// Tier A: files that name the release or its tracks.
    fn by_ids(&self) -> Vec<Edition> {
        let release_of: HashMap<i32, i32> =
            self.data.releases.iter().flat_map(|(r, ts)| ts.iter().map(move |t| (t.id, *r))).collect();
        let mut pools: BTreeMap<i32, BTreeSet<usize>> = BTreeMap::new();
        for (i, f) in self.files.iter().enumerate() {
            let named = f.releases.iter().filter_map(|r| self.data.release_ids.get(r));
            let of_tracks = self.tracks[i].iter().filter_map(|t| release_of.get(t));
            for r in named.chain(of_tracks) {
                pools.entry(*r).or_default().insert(i);
            }
        }
        self.editions(Tier::A, pools)
    }

    /// Tier B: every medium has a disc with the ID and number of tracks.
    fn by_discs(&self) -> Vec<Edition> {
        let mut of_disc: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, f) in self.files.iter().enumerate() {
            for d in &f.discs {
                of_disc.entry(d).or_default().push(i);
            }
        }
        // Medium → the files of its discs, by track count.
        let mut of_medium: HashMap<i32, Vec<(i32, &[usize])>> = HashMap::new();
        for (disc, files) in &of_disc {
            for (medium, count) in self.data.discs.get(*disc).into_iter().flatten() {
                of_medium.entry(*medium).or_default().push((*count, files));
            }
        }
        let mut out = vec![];
        'releases: for (release, tracks) in &self.data.releases {
            let mut mapped = vec![];
            for tracks in tracks.chunk_by(|a, b| a.medium == b.medium) {
                let discs = of_medium.get(&tracks[0].medium).into_iter().flatten();
                let files: BTreeSet<usize> =
                    discs.filter(|(n, _)| *n as usize == tracks.len()).flat_map(|(_, f)| f.iter().copied()).collect();
                let files: Vec<usize> = files.into_iter().collect();
                match self.assign(tracks, &files, true) {
                    Some(m) => mapped.extend(m),
                    None => continue 'releases,
                }
            }
            if distinct(&mapped) {
                out.push(Edition { release: *release, tier: Tier::B, tracks: mapped });
            }
        }
        out
    }

    /// Tier C: all recordings, in one directory or joined across directories.
    fn by_recordings(&self) -> Vec<Edition> {
        let mut pools: BTreeMap<i32, BTreeSet<usize>> = BTreeMap::new();
        for (release, tracks) in &self.data.releases {
            if tracks.iter().all(|t| self.by_recording.contains_key(&t.recording)) {
                let files: BTreeSet<usize> =
                    tracks.iter().flat_map(|t| self.by_recording[&t.recording].iter().copied()).collect();
                if tracks.len() >= MIN_JOINED_TRACKS || self.in_own_directory(tracks, &files) {
                    pools.insert(*release, files);
                }
            }
        }
        self.editions(Tier::C, pools)
    }

    /// Whether a directory contains all the tracks and nothing else.
    fn in_own_directory(&self, tracks: &[Track], files: &BTreeSet<usize>) -> bool {
        let dirs: BTreeSet<&str> = files
            .iter()
            .flat_map(|i| std::path::Path::new(&self.files[*i].dir).ancestors().filter_map(|a| a.to_str()))
            .collect();
        dirs.into_iter().any(|d| {
            let inside = &self.by_directory[d];
            inside.iter().all(|i| files.contains(i))
                && tracks.iter().all(|t| inside.iter().any(|i| self.recordings[*i].contains(&t.recording)))
        })
    }

    fn editions(&self, tier: Tier, pools: BTreeMap<i32, BTreeSet<usize>>) -> Vec<Edition> {
        let edition = |(release, pool): (i32, BTreeSet<usize>)| {
            let pool: Vec<usize> = pool.into_iter().collect();
            let tracks = self.assign(self.data.releases.get(&release)?, &pool, false)?;
            Some(Edition { release, tier, tracks })
        };
        pools.into_iter().filter_map(edition).collect()
    }
}

fn distinct(tracks: &[Mapped]) -> bool {
    tracks.iter().map(|m| m.file).collect::<HashSet<_>>().len() == tracks.len()
}

/// Releases that fit the same files form one candidate. It is in tier D if
/// several of them share the best evidence.
fn group(editions: Vec<Edition>) -> Vec<Candidate> {
    let mut groups: BTreeMap<BTreeSet<i64>, Vec<Edition>> = BTreeMap::new();
    for e in editions {
        groups.entry(e.tracks.iter().map(|m| m.file).collect()).or_default().push(e);
    }
    let mut of_file: HashMap<i64, Vec<&BTreeSet<i64>>> = HashMap::new();
    for set in groups.keys() {
        for f in set {
            of_file.entry(*f).or_default().push(set);
        }
    }
    // What is part of a larger release needs more than recording IDs.
    let part = |set: &BTreeSet<i64>| {
        let first = set.first().expect("a release has tracks");
        of_file[first].iter().any(|o| o.len() > set.len() && set.is_subset(o))
    };
    let mut out = vec![];
    for (set, editions) in &groups {
        let mut editions = editions.clone();
        editions.sort_by_key(|e| (e.tier, e.release));
        let mut seen = HashSet::new();
        editions.retain(|e| seen.insert(e.release)); // the best evidence for each
        let best = editions[0].tier;
        if best == Tier::C && part(set) {
            continue;
        }
        let tied = editions.iter().filter(|e| e.tier == best).count() > 1;
        out.push(Candidate { tier: if tied { Tier::D } else { best }, editions });
    }
    out
}
