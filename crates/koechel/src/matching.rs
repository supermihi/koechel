//! Matching files to releases (D43; rules in docs/reference/files.md): [`candidates`] is a pure function of
//! the files and of MB's data. Reading and storing: `candidates.rs`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use koechel_api::{Evidence, Ground, Strength};

use crate::mbdata::{Data, Ids, MbTrack};

/// The kind of evidence that nominates a release, the strongest first. It
/// orders candidates and their editions; clients see only its [`Strength`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// Release or MB track IDs.
    A,
    /// Disc IDs, confirmed by MB recording IDs or durations.
    B,
    /// MB recording IDs.
    C,
    /// Several releases share the best evidence; never that of an edition.
    D,
}

impl Tier {
    pub const ALL: [Tier; 4] = [Tier::A, Tier::B, Tier::C, Tier::D];

    pub fn strength(self) -> Strength {
        if self == Tier::D { Strength::Ambiguous } else { Strength::Unique }
    }
}

/// How far a file's duration may be from its MB track's, to confirm it.
const TOLERANCE_MS: i64 = 3000;

/// Releases with fewer MB tracks need a directory that contains just them.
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
    pub mb_tracks: BTreeSet<String>,
    pub mb_recordings: BTreeSet<String>,
    pub discs: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct Mapped {
    pub mb_track: MbTrack,
    pub file: i64,
    pub evidence: Evidence,
    /// The file has MB recording IDs, but not that of the MB track.
    pub conflict: bool,
}

/// A release all of whose MB tracks have a file.
#[derive(Debug, Clone)]
pub struct Edition {
    pub release: i32,
    pub tier: Tier,
    /// All the ways the files point to it, also those of weaker tiers.
    pub grounds: BTreeSet<Ground>,
    pub mb_tracks: Vec<Mapped>,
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
        ids.mb_tracks.extend(f.mb_tracks.iter().cloned());
        ids.mb_recordings.extend(f.mb_recordings.iter().cloned());
        ids.discs.extend(f.discs.iter().cloned());
    }
    ids
}

struct Matcher<'a> {
    files: &'a [File],
    data: &'a Data,
    mb_recordings: Vec<HashSet<i32>>,
    mb_tracks: Vec<HashSet<i32>>,
    by_mb_recording: HashMap<i32, Vec<usize>>,
    by_directory: HashMap<&'a str, Vec<usize>>,
}

pub fn candidates(files: &[File], data: &Data) -> Vec<Candidate> {
    let m = Matcher::new(files, data);
    let mut editions = m.by_ids();
    editions.extend(m.by_discs());
    editions.extend(m.by_mb_recordings());
    group(editions)
}

impl<'a> Matcher<'a> {
    fn new(files: &'a [File], data: &'a Data) -> Self {
        let known = |of: &BTreeMap<String, i32>, ids: &BTreeSet<String>| ids.iter().filter_map(|i| of.get(i).copied()).collect();
        let mb_recordings: Vec<HashSet<i32>> = files.iter().map(|f| known(&data.mb_recording_ids, &f.mb_recordings)).collect();
        let mb_tracks = files.iter().map(|f| known(&data.mb_track_ids, &f.mb_tracks)).collect();
        let mut by_mb_recording: HashMap<i32, Vec<usize>> = HashMap::new();
        for (i, rs) in mb_recordings.iter().enumerate() {
            for r in rs {
                by_mb_recording.entry(*r).or_default().push(i);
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
        Self { files, data, mb_recordings, mb_tracks, by_mb_recording, by_directory }
    }

    /// Give each MB track a file of `pool` with its MB track or MB recording ID; with
    /// `durations`, otherwise one at its position with its duration. `None`
    /// unless every MB track gets one.
    fn assign(&self, mb_tracks: &[MbTrack], pool: &[usize], durations: bool) -> Option<Vec<Mapped>> {
        let mut free: BTreeSet<usize> = pool.iter().copied().collect();
        let mut out: Vec<Option<Mapped>> = vec![None; mb_tracks.len()];
        // Directories contributing most of the release come first.
        let mut weight: HashMap<&str, usize> = HashMap::new();
        for i in &free {
            *weight.entry(&self.files[*i].dir).or_default() += 1;
        }
        let same_place = |f: &File, t: &MbTrack| (f.position != Some(t.position), f.disc.is_some_and(|d| d != t.disc));
        let best = |candidates: Vec<usize>, t: &MbTrack| {
            candidates.into_iter().min_by_key(|i| {
                let f = &self.files[*i];
                (std::cmp::Reverse(weight[f.dir.as_str()]), same_place(f, t), &f.path)
            })
        };
        let steps: &[Evidence] = match durations {
            true => &[Evidence::MbTrack, Evidence::MbRecording, Evidence::Duration],
            false => &[Evidence::MbTrack, Evidence::MbRecording],
        };
        for evidence in steps.iter().copied() {
            // Exact positions first, so that an MB recording which occurs twice
            // takes the right file each time.
            for exact in [true, false] {
                for (t, slot) in mb_tracks.iter().zip(&mut out) {
                    if slot.is_some() {
                        continue;
                    }
                    let fits = |i: &usize| {
                        let f = &self.files[*i];
                        let there = same_place(f, t) == (false, false);
                        (there || !exact)
                            && match evidence {
                                Evidence::MbTrack => self.mb_tracks[*i].contains(&t.id),
                                Evidence::MbRecording => self.mb_recordings[*i].contains(&t.mb_recording),
                                Evidence::Duration => {
                                    there && matches!((f.duration_ms, t.length_ms),
                                        (Some(f), Some(t)) if (f - i64::from(t)).abs() <= TOLERANCE_MS)
                                }
                            }
                    };
                    if let Some(i) = best(free.iter().copied().filter(fits).collect(), t) {
                        free.remove(&i);
                        let conflict = !self.mb_recordings[i].is_empty() && !self.mb_recordings[i].contains(&t.mb_recording);
                        *slot = Some(Mapped { mb_track: *t, file: self.files[i].id, evidence, conflict });
                    }
                }
            }
        }
        out.into_iter().collect()
    }

    /// Tier A: files that name the release or its MB tracks.
    fn by_ids(&self) -> Vec<Edition> {
        let release_of: HashMap<i32, i32> =
            self.data.releases.iter().flat_map(|(r, ts)| ts.iter().map(move |t| (t.id, *r))).collect();
        let mut pools: BTreeMap<i32, (BTreeSet<usize>, BTreeSet<Ground>)> = BTreeMap::new();
        for (i, f) in self.files.iter().enumerate() {
            let named = f.releases.iter().filter_map(|r| self.data.release_ids.get(r)).map(|r| (r, Ground::ReleaseId));
            let of_tracks = self.mb_tracks[i].iter().filter_map(|t| release_of.get(t)).map(|r| (r, Ground::MbTrackIds));
            for (r, ground) in named.chain(of_tracks) {
                let pool = pools.entry(*r).or_default();
                pool.0.insert(i);
                pool.1.insert(ground);
            }
        }
        self.editions(Tier::A, pools)
    }

    /// Tier B: every medium has a disc with the ID and number of MB tracks.
    fn by_discs(&self) -> Vec<Edition> {
        let mut of_disc: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, f) in self.files.iter().enumerate() {
            for d in &f.discs {
                of_disc.entry(d).or_default().push(i);
            }
        }
        // Medium → the files of its discs, by MB track count.
        let mut of_medium: HashMap<i32, Vec<(i32, &[usize])>> = HashMap::new();
        for (disc, files) in &of_disc {
            for (medium, count) in self.data.discs.get(*disc).into_iter().flatten() {
                of_medium.entry(*medium).or_default().push((*count, files));
            }
        }
        let mut out = vec![];
        'releases: for (release, mb_tracks) in &self.data.releases {
            let mut mapped = vec![];
            for mb_tracks in mb_tracks.chunk_by(|a, b| a.medium == b.medium) {
                let discs = of_medium.get(&mb_tracks[0].medium).into_iter().flatten();
                let files: BTreeSet<usize> =
                    discs.filter(|(n, _)| *n as usize == mb_tracks.len()).flat_map(|(_, f)| f.iter().copied()).collect();
                let files: Vec<usize> = files.into_iter().collect();
                match self.assign(mb_tracks, &files, true) {
                    Some(m) => mapped.extend(m),
                    None => continue 'releases,
                }
            }
            if distinct(&mapped) {
                out.push(Edition { release: *release, tier: Tier::B, grounds: [Ground::DiscIds].into(), mb_tracks: mapped });
            }
        }
        out
    }

    /// Tier C: all MB recordings, in one directory or joined across directories.
    fn by_mb_recordings(&self) -> Vec<Edition> {
        let mut pools: BTreeMap<i32, (BTreeSet<usize>, BTreeSet<Ground>)> = BTreeMap::new();
        for (release, mb_tracks) in &self.data.releases {
            if mb_tracks.iter().all(|t| self.by_mb_recording.contains_key(&t.mb_recording)) {
                let files: BTreeSet<usize> =
                    mb_tracks.iter().flat_map(|t| self.by_mb_recording[&t.mb_recording].iter().copied()).collect();
                let mut grounds = BTreeSet::from([Ground::MbRecordingIds]);
                if self.in_own_directory(mb_tracks, &files) {
                    grounds.insert(Ground::OwnDirectory);
                }
                if mb_tracks.len() >= MIN_JOINED_TRACKS || grounds.contains(&Ground::OwnDirectory) {
                    pools.insert(*release, (files, grounds));
                }
            }
        }
        self.editions(Tier::C, pools)
    }

    /// Whether a directory contains all the MB tracks and nothing else.
    fn in_own_directory(&self, mb_tracks: &[MbTrack], files: &BTreeSet<usize>) -> bool {
        let dirs: BTreeSet<&str> = files
            .iter()
            .flat_map(|i| std::path::Path::new(&self.files[*i].dir).ancestors().filter_map(|a| a.to_str()))
            .collect();
        dirs.into_iter().any(|d| {
            let inside = &self.by_directory[d];
            inside.iter().all(|i| files.contains(i))
                && mb_tracks.iter().all(|t| inside.iter().any(|i| self.mb_recordings[*i].contains(&t.mb_recording)))
        })
    }

    fn editions(&self, tier: Tier, pools: BTreeMap<i32, (BTreeSet<usize>, BTreeSet<Ground>)>) -> Vec<Edition> {
        let edition = |(release, (pool, grounds)): (i32, (BTreeSet<usize>, BTreeSet<Ground>))| {
            let pool: Vec<usize> = pool.into_iter().collect();
            let mb_tracks = self.assign(self.data.releases.get(&release)?, &pool, false)?;
            Some(Edition { release, tier, grounds, mb_tracks })
        };
        pools.into_iter().filter_map(edition).collect()
    }
}

fn distinct(mb_tracks: &[Mapped]) -> bool {
    mb_tracks.iter().map(|m| m.file).collect::<HashSet<_>>().len() == mb_tracks.len()
}

/// Releases that fit the same files form one candidate. It is in tier D if
/// several of them share the best evidence.
fn group(editions: Vec<Edition>) -> Vec<Candidate> {
    let mut groups: BTreeMap<BTreeSet<i64>, Vec<Edition>> = BTreeMap::new();
    for e in editions {
        groups.entry(e.mb_tracks.iter().map(|m| m.file).collect()).or_default().push(e);
    }
    let mut of_file: HashMap<i64, Vec<&BTreeSet<i64>>> = HashMap::new();
    for set in groups.keys() {
        for f in set {
            of_file.entry(*f).or_default().push(set);
        }
    }
    // What is part of a larger release needs more than MB recording IDs.
    let part = |set: &BTreeSet<i64>| {
        let first = set.first().expect("a release has tracks");
        of_file[first].iter().any(|o| o.len() > set.len() && set.is_subset(o))
    };
    let mut out = vec![];
    for (set, editions) in &groups {
        let mut editions = editions.clone();
        editions.sort_by_key(|e| (e.tier, e.release));
        let mut grounds: HashMap<i32, BTreeSet<Ground>> = HashMap::new();
        for e in &editions {
            grounds.entry(e.release).or_default().extend(&e.grounds);
        }
        let mut seen = HashSet::new();
        editions.retain(|e| seen.insert(e.release)); // the best evidence for each, with all grounds
        for e in &mut editions {
            e.grounds = grounds.remove(&e.release).unwrap_or_default();
        }
        let best = editions[0].tier;
        if best == Tier::C && part(set) {
            continue;
        }
        let tied = editions.iter().filter(|e| e.tier == best).count() > 1;
        out.push(Candidate { tier: if tied { Tier::D } else { best }, editions });
    }
    out
}
