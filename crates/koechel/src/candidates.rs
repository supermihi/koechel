//! Candidates in `collection.sqlite` (D43): running a match, and reading its
//! outcome. The rules are in `matching.rs`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use koechel_api::{
    Amount, CandidateDetail, CandidateEdition, CandidateList, CandidateSummary, CandidateMbTrack, DirectoryProgress,
    Evidence, Ground, MatchStatus, Progress, ProgressCounts, ReleaseState, Strength, StrengthAmount,
};
use rusqlite::params;

use crate::collection::{Collection, IdKind, child, identification, in_scope, is_root, normal, within, write};
use crate::matching::{self, Candidate, File, Tier};
use crate::mbdata::{Data, Details, Source};

/// (id, size, mtime)
type Seen = (i64, i64, i64);

fn tier_name(t: Tier) -> &'static str {
    match t {
        Tier::A => "A",
        Tier::B => "B",
        Tier::C => "C",
        Tier::D => "D",
    }
}

fn tier(name: &str) -> Result<Tier> {
    Tier::ALL.into_iter().find(|t| tier_name(*t) == name).with_context(|| format!("unknown tier {name}"))
}

const EVIDENCE: [(Evidence, &str); 3] =
    [(Evidence::MbTrack, "mb_track"), (Evidence::MbRecording, "mb_recording"), (Evidence::Duration, "duration")];

fn evidence_name(e: Evidence) -> &'static str {
    EVIDENCE.iter().find(|(x, _)| *x == e).expect("all are listed").1
}

/// The number at the start of e.g. "3/12".
fn number(s: &str) -> Option<i32> {
    let digits = s.trim().split(|c: char| !c.is_ascii_digit()).next()?;
    digits.parse().ok()
}

impl Collection {
    /// The files that can be matched: readable, there, in scope, neither
    /// parked nor matched.
    fn open_files(&self) -> Result<Vec<(Seen, String, Option<i64>)>> {
        let (settings, marks) = (self.settings()?, self.marks()?);
        let mut stmt = self.conn.prepare(
            "SELECT id, size, mtime_ns, path, duration_ms FROM file
             WHERE missing_since IS NULL AND error IS NULL ORDER BY path",
        )?;
        let all = stmt
            .query_map([], |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?), r.get(3)?, r.get(4)?)))?
            .collect::<rusqlite::Result<Vec<(Seen, String, Option<i64>)>>>()?;
        let open = |p: &String| in_scope(&settings, p) && !marks.parked(p) && self.decisions.release_of(p).is_none();
        Ok(all.into_iter().filter(|(_, p, _)| open(p)).collect())
    }

    /// The ids of the files of the collection's releases.
    fn matched_files(&self) -> Result<HashSet<i64>> {
        let mut stmt = self.conn.prepare("SELECT id, path FROM file")?;
        let all = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<(i64, String)>>>()?;
        Ok(all.into_iter().filter(|(_, p)| self.decisions.release_of(p).is_some()).map(|(id, _)| id).collect())
    }

    fn match_input(&self) -> Result<(Vec<Seen>, Vec<File>)> {
        let mut seen = vec![];
        let mut files: Vec<File> = vec![];
        let mut index = HashMap::new();
        for (s, path, duration_ms) in self.open_files()? {
            index.insert(s.0, files.len());
            seen.push(s);
            let dir = Path::new(&path).parent().and_then(Path::to_str).unwrap_or_default().to_string();
            files.push(File { id: s.0, dir, path, duration_ms, ..File::default() });
        }
        let mut stmt = self.conn.prepare("SELECT file, key, value FROM tag ORDER BY file, pos")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let Some(i) = index.get(&r.get::<_, i64>(0)?) else { continue };
            let f = &mut files[*i];
            let (key, value): (String, String) = (r.get(1)?, r.get(2)?);
            match key.as_str() {
                "tracknumber" | "trck" | "trkn" => f.position = f.position.or(number(&value)),
                "discnumber" | "tpos" | "disk" => f.disc = f.disc.or(number(&value)),
                _ => {}
            }
            let Some(kind) = identification(&key, &value) else { continue };
            let value = value.trim_matches(|c: char| c.is_whitespace() || c == '\0');
            match kind {
                IdKind::Release => f.releases.insert(value.to_lowercase()),
                IdKind::MbTrack => f.mb_tracks.insert(value.to_lowercase()),
                IdKind::MbRecording => f.mb_recordings.insert(value.to_lowercase()),
                // An MB disc ID is case-sensitive, a CDDB ID is not.
                IdKind::Disc if value.len() == 28 && value.ends_with('-') => f.discs.insert(value.to_string()),
                IdKind::Disc => f.discs.insert(value.split('+').next().unwrap_or_default().to_lowercase()),
            };
        }
        Ok((seen, files))
    }

    /// Replace all candidates.
    fn store(&mut self, seen: &[Seen], all: &[Candidate], details: &BTreeMap<i32, Details>) -> Result<()> {
        let tx = write(&mut self.conn)?;
        tx.execute_batch(
            "DELETE FROM candidate_mb_track; DELETE FROM candidate_release; DELETE FROM candidate; DELETE FROM match_input;",
        )?;
        {
            let mut input = tx.prepare("INSERT INTO match_input (file, size, mtime_ns) VALUES (?1, ?2, ?3)")?;
            for s in seen {
                input.execute(params![s.0, s.1, s.2])?;
            }
            let mut candidate = tx.prepare("INSERT INTO candidate (tier) VALUES (?1) RETURNING id")?;
            let mut release = tx.prepare(
                "INSERT INTO candidate_release (candidate, tier, grounds, release_mbid, group_mbid, title, artist, date,
                   country, format, catalog_number) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) RETURNING id",
            )?;
            let mut mb_track = tx.prepare(
                "INSERT INTO candidate_mb_track (release, disc, position, track_mbid, recording_mbid, title, length_ms,
                   file, evidence, conflict) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;
            for c in all {
                let id: i64 = candidate.query_row([tier_name(c.tier)], |r| r.get(0))?;
                for e in &c.editions {
                    let d = details.get(&e.release).context("MB has changed during the match, please repeat it")?;
                    let grounds = e.grounds.iter().map(|g| g.name()).collect::<Vec<_>>().join(",");
                    let row = params![
                        id, tier_name(e.tier), grounds, d.mbid, d.group_mbid, d.title, d.artist, d.date, d.country, d.format,
                        d.catalog_number
                    ];
                    let rid: i64 = release.query_row(row, |r| r.get(0))?;
                    for m in &e.mb_tracks {
                        let t = &m.mb_track;
                        let (mbid, mb_recording, title) =
                            d.mb_tracks.get(&t.id).context("MB has changed during the match, please repeat it")?;
                        mb_track.execute(params![
                            rid, t.disc, t.position, mbid, mb_recording, title, t.length_ms, m.file,
                            evidence_name(m.evidence), m.conflict
                        ])?;
                    }
                }
            }
        }
        Ok(tx.commit()?)
    }

    /// The candidates of these strengths (all if empty) with a file in
    /// `path`, at most `limit` of them from `offset` on. Those with a matched
    /// file are left out, those with another file that cannot be matched any
    /// more are hidden.
    pub fn candidates(
        &self,
        strengths: &[Strength],
        path: Option<&str>,
        limit: Option<usize>,
        offset: usize,
    ) -> Result<CandidateList> {
        let path: Option<String> = path.map(normal);
        let matched = self.matched_files()?;
        let open: HashMap<i64, (Seen, String)> = self.open_files()?.into_iter().map(|(s, p, _)| (s.0, (s, p))).collect();
        let outdated = self.outdated(open.values().map(|(s, _)| s))?;

        let mut out: Vec<(Tier, Vec<String>, CandidateSummary)> = vec![];
        let mut hidden = 0;
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.tier, r.id, r.title, r.artist,
               (SELECT count(*) FROM candidate_release x WHERE x.candidate = c.id),
               (SELECT count(DISTINCT group_mbid) FROM candidate_release x WHERE x.candidate = c.id)
             FROM candidate c JOIN candidate_release r ON r.id = (SELECT min(id) FROM candidate_release WHERE candidate = c.id)",
        )?;
        let mut mb_tracks = self.conn.prepare("SELECT file, conflict FROM candidate_mb_track WHERE release = ?1")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let t = tier(&r.get::<_, String>(1)?)?;
            if !strengths.is_empty() && !strengths.contains(&t.strength()) {
                continue;
            }
            let files = mb_tracks
                .query_map([r.get::<_, i64>(2)?], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<(i64, bool)>>>()?;
            if files.iter().any(|(f, _)| matched.contains(f)) {
                continue;
            }
            let paths: Option<Vec<String>> = files.iter().map(|(f, _)| open.get(f).map(|o| o.1.clone())).collect();
            let Some(mut paths) = paths else {
                hidden += 1;
                continue;
            };
            paths.sort();
            if path.as_ref().is_some_and(|d| !paths.iter().any(|p| within(p, d))) {
                continue;
            }
            let directories: BTreeSet<&Path> = paths.iter().filter_map(|p| Path::new(p).parent()).collect();
            let summary = CandidateSummary {
                id: r.get(0)?,
                strength: t.strength(),
                title: r.get(3)?,
                artist: r.get(4)?,
                editions: r.get(5)?,
                albums: r.get(6)?,
                files: files.len() as u64,
                directories: directories.len() as u64,
                conflicts: files.iter().filter(|(_, c)| *c).count() as u64,
            };
            out.push((t, paths, summary));
        }
        out.sort_by(|(t, p, a), (u, q, b)| (t, a.directories, p).cmp(&(u, b.directories, q)));
        let total = out.len() as u64;
        let page = out.into_iter().skip(offset).take(limit.unwrap_or(usize::MAX));
        Ok(CandidateList { outdated, hidden, total, candidates: page.map(|(_, _, s)| s).collect() })
    }

    /// Whether the last match has not seen one of these files as it is now.
    fn outdated<'a>(&self, open: impl IntoIterator<Item = &'a Seen>) -> Result<bool> {
        let input: HashSet<Seen> = self
            .conn
            .prepare("SELECT file, size, mtime_ns FROM match_input")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(open.into_iter().any(|s| !input.contains(s)))
    }

    /// Where the files of the directory `path`, or of everything, stand;
    /// `None` if `path` is not a directory of the inventory.
    pub fn progress(&self, path: Option<&str>) -> Result<Option<Progress>> {
        let (s, marks) = (self.settings()?, self.marks()?);
        let path: Option<String> = path.map(normal);
        let path = path.as_deref();
        if path.is_some_and(|p| !in_scope(&s, p)) {
            return Ok(None);
        }
        let open = self.open_files()?;
        let outdated = self.outdated(open.iter().map(|(s, _, _)| s))?;
        let open: HashSet<i64> = open.iter().map(|(s, _, _)| s.0).collect();

        // The strongest candidate of a file among those shown (see `candidates`).
        let mut members: BTreeMap<i64, (Strength, Vec<i64>)> = BTreeMap::new();
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.tier, t.file FROM candidate c
             JOIN candidate_mb_track t ON t.release = (SELECT min(id) FROM candidate_release WHERE candidate = c.id)",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let t = tier(&r.get::<_, String>(1)?)?.strength();
            members.entry(r.get(0)?).or_insert_with(|| (t, vec![])).1.push(r.get(2)?);
        }
        let mut best: HashMap<i64, Strength> = HashMap::new();
        for (t, files) in members.into_values().filter(|(_, files)| files.iter().all(|f| open.contains(f))) {
            for f in files {
                best.entry(f).and_modify(|b| *b = (*b).min(t)).or_insert(t);
            }
        }

        let empty = || ProgressCounts {
            candidates: Strength::ALL.map(|strength| StrengthAmount { strength, amount: Amount::default() }).to_vec(),
            ..ProgressCounts::default()
        };
        let mut total = empty();
        let mut children: BTreeMap<String, ProgressCounts> = BTreeMap::new();
        if path.is_none() {
            children.extend(s.roots.iter().map(|r| (r.path.clone(), empty())));
        }
        let mut stmt = self.conn.prepare(
            "SELECT id, path, size, coalesce(duration_ms, 0), error IS NOT NULL FROM file WHERE missing_since IS NULL",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let (id, file, size, duration, error): (i64, String, i64, i64, bool) =
                (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
            if !in_scope(&s, &file) || path.is_some_and(|p| !within(&file, p)) {
                continue;
            }
            let Some(child) = child(&s, path, &file) else { continue };
            let amount = Amount { files: 1, duration_ms: duration.max(0) as u64, bytes: size.max(0) as u64 };
            let child = child.map(|c| children.entry(c).or_insert_with(empty));
            for c in [Some(&mut total), child].into_iter().flatten() {
                c.all.add(amount);
                let release = self.decisions.release_of(&file).map(|r| r.state);
                let part = if release == Some(ReleaseState::Added) {
                    &mut c.added
                } else if release == Some(ReleaseState::Identified) {
                    &mut c.identified
                } else if marks.parked(&file) {
                    &mut c.parked
                } else if error {
                    &mut c.unreadable
                } else if let Some(t) = best.get(&id) {
                    &mut c.candidates[*t as usize].amount
                } else {
                    &mut c.unproposed
                };
                part.add(amount);
            }
        }
        if path.is_some_and(|p| total.all.files == 0 && !is_root(&s, p)) {
            return Ok(None);
        }
        Ok(Some(Progress {
            path: path.map(str::to_string),
            outdated,
            total,
            children: children.into_iter().map(|(path, counts)| DirectoryProgress { path, counts }).collect(),
        }))
    }

    pub fn candidate(&self, id: i64) -> Result<Option<CandidateDetail>> {
        let Some(summary) = self.candidates(&[], None, None, 0)?.candidates.into_iter().find(|c| c.id == id) else {
            return Ok(None);
        };
        let mut mb_tracks = self.conn.prepare(
            "SELECT t.disc, t.position, t.track_mbid, t.recording_mbid, t.title, t.length_ms, f.path, f.duration_ms,
               t.evidence, t.conflict
             FROM candidate_mb_track t JOIN file f ON f.id = t.file WHERE t.release = ?1 ORDER BY t.disc, t.position",
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT id, grounds, release_mbid, group_mbid, title, artist, date, country, format, catalog_number
             FROM candidate_release WHERE candidate = ?1 ORDER BY id",
        )?;
        let mut rows = stmt.query([id])?;
        let mut editions = vec![];
        while let Some(r) = rows.next()? {
            let of_release = mb_tracks.query_map([r.get::<_, i64>(0)?], |t| {
                let name: String = t.get(8)?;
                Ok(CandidateMbTrack {
                    disc: t.get(0)?,
                    position: t.get(1)?,
                    mb_track_id: t.get(2)?,
                    mb_recording_id: t.get(3)?,
                    title: t.get(4)?,
                    length_ms: t.get(5)?,
                    file: t.get(6)?,
                    file_duration_ms: t.get(7)?,
                    evidence: EVIDENCE.iter().find(|(_, n)| *n == name).map_or(Evidence::MbRecording, |(e, _)| *e),
                    conflict: t.get(9)?,
                })
            })?;
            let of_release = of_release.collect::<rusqlite::Result<_>>()?;
            let grounds: String = r.get(1)?;
            editions.push(CandidateEdition {
                grounds: Ground::ALL.into_iter().filter(|g| grounds.split(',').any(|n| n == g.name())).collect(),
                release_id: r.get(2)?,
                album_id: r.get(3)?,
                title: r.get(4)?,
                artist: r.get(5)?,
                date: r.get(6)?,
                country: r.get(7)?,
                format: r.get(8)?,
                catalog_number: r.get(9)?,
                mb_tracks: of_release,
            });
        }
        Ok(Some(CandidateDetail { summary, editions }))
    }
}

/// The match of a server process: at most one at a time.
#[derive(Clone)]
pub struct MatchRunner {
    db: PathBuf,
    mb: Source,
    status: Arc<Mutex<MatchStatus>>,
}

impl MatchRunner {
    pub fn new(db: &Path, mb: &Source) -> Self {
        Self { db: db.to_path_buf(), mb: mb.clone(), status: Arc::default() }
    }

    fn update<T>(&self, f: impl FnOnce(&mut MatchStatus) -> T) -> T {
        f(&mut self.status.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn status(&self) -> MatchStatus {
        self.update(|s| s.clone())
    }

    /// Start a match on a background thread; false if one is running.
    pub fn start(&self) -> bool {
        let free = self.claim();
        if free {
            let me = self.clone();
            std::thread::spawn(move || me.run_claimed());
        }
        free
    }

    /// Mark a match running; false if one is.
    pub(crate) fn claim(&self) -> bool {
        self.update(|s| {
            let free = !s.running;
            if free {
                *s = MatchStatus { running: true, ..MatchStatus::default() };
            }
            free
        })
    }

    /// Run the match that [`Self::claim`] marked, on this thread.
    pub(crate) fn run_claimed(&self) {
        let result = std::panic::catch_unwind(|| self.run()).unwrap_or_else(|_| bail!("the match crashed"));
        self.update(|s| match result {
            Ok(done) => *s = done,
            Err(e) => *s = MatchStatus { failure: Some(format!("{e:#}")), ..MatchStatus::default() },
        });
    }

    fn run(&self) -> Result<MatchStatus> {
        let mut c = Collection::open(&self.db)?;
        let mut mb = self.mb.open()?;
        let (seen, files) = c.match_input()?;
        let ids = matching::ids(&files);
        let data: Data = mb.data(&ids)?;
        let all = matching::candidates(&files, &data);
        // Before the details, which an extract hands over only once.
        let names = mb.names(&c.unnamed()?.into_iter().collect())?;
        c.set_names(&names.into_iter().collect())?;
        let releases = all.iter().flat_map(|c| c.editions.iter().map(|e| e.release)).collect();
        c.store(&seen, &all, &mb.details(&releases)?)?;

        let matched: HashSet<i64> = all.iter().flat_map(|c| c.editions[0].mb_tracks.iter().map(|m| m.file)).collect();
        let unknown = |ids: &BTreeSet<String>, known: &BTreeMap<String, i32>| {
            ids.iter().filter(|i| !known.contains_key(*i)).count() as u64
        };
        Ok(MatchStatus {
            running: false,
            failure: None,
            files: files.len() as u64,
            matched_files: matched.len() as u64,
            candidates: all.len() as u64,
            unknown_ids: unknown(&ids.releases, &data.release_ids)
                + unknown(&ids.mb_tracks, &data.mb_track_ids)
                + unknown(&ids.mb_recordings, &data.mb_recording_ids)
                + ids.discs.iter().filter(|d| !data.discs.contains_key(*d)).count() as u64,
        })
    }
}
