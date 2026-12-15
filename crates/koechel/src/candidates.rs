//! Candidates in `collection.sqlite` (D50): running a match, and reading its
//! outcome. The rules are in `matching.rs`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use koechel_api::{
    CandidateDetail, CandidateEdition, CandidateList, CandidateSummary, CandidateMbTrack, Evidence, MatchStatus, Tier,
};
use rusqlite::params;

use crate::collection::{Collection, IdKind, identification, in_scope, within, write};
use crate::matching::{self, Candidate, File};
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
    /// The files that can be matched: readable, there, in scope, not parked.
    fn open_files(&self) -> Result<Vec<(Seen, String, Option<i64>)>> {
        let (settings, marks) = (self.settings()?, self.marks()?);
        let mut stmt = self.conn.prepare(
            "SELECT id, size, mtime_ns, path, duration_ms FROM file
             WHERE missing_since IS NULL AND error IS NULL ORDER BY path",
        )?;
        let all = stmt
            .query_map([], |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?), r.get(3)?, r.get(4)?)))?
            .collect::<rusqlite::Result<Vec<(Seen, String, Option<i64>)>>>()?;
        Ok(all.into_iter().filter(|(_, p, _)| in_scope(&settings, p) && !marks.parked(p)).collect())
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
                "INSERT INTO candidate_release (candidate, tier, release_mbid, group_mbid, title, artist, date, country,
                   format, catalog_number) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) RETURNING id",
            )?;
            let mut mb_track = tx.prepare(
                "INSERT INTO candidate_mb_track (release, disc, position, track_mbid, recording_mbid, title, length_ms,
                   file, evidence, conflict) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;
            for c in all {
                let id: i64 = candidate.query_row([tier_name(c.tier)], |r| r.get(0))?;
                for e in &c.editions {
                    let d = details.get(&e.release).context("MB has changed during the match, please repeat it")?;
                    let row = params![
                        id, tier_name(e.tier), d.mbid, d.group_mbid, d.title, d.artist, d.date, d.country, d.format,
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

    /// The candidates of these tiers (all if empty) with a file in `path`.
    /// Those with a file that cannot be matched any more are hidden.
    pub fn candidates(&self, tiers: &[Tier], path: Option<&str>) -> Result<CandidateList> {
        let path: Option<String> =
            path.map(|p| Path::new(p).components().collect::<PathBuf>().to_string_lossy().into_owned());
        let open: HashMap<i64, (Seen, String)> = self.open_files()?.into_iter().map(|(s, p, _)| (s.0, (s, p))).collect();
        let input: HashSet<Seen> = self
            .conn
            .prepare("SELECT file, size, mtime_ns FROM match_input")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let outdated = open.values().any(|(s, _)| !input.contains(s));

        let mut out: Vec<(Vec<String>, CandidateSummary)> = vec![];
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
            if !tiers.is_empty() && !tiers.contains(&t) {
                continue;
            }
            let files = mb_tracks
                .query_map([r.get::<_, i64>(2)?], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<(i64, bool)>>>()?;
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
                tier: t,
                title: r.get(3)?,
                artist: r.get(4)?,
                editions: r.get(5)?,
                albums: r.get(6)?,
                files: files.len() as u64,
                directories: directories.len() as u64,
                conflicts: files.iter().filter(|(_, c)| *c).count() as u64,
            };
            out.push((paths, summary));
        }
        out.sort_by(|(p, a), (q, b)| (a.tier, a.directories, p).cmp(&(b.tier, b.directories, q)));
        Ok(CandidateList { outdated, hidden, candidates: out.into_iter().map(|(_, s)| s).collect() })
    }

    pub fn candidate(&self, id: i64) -> Result<Option<CandidateDetail>> {
        let Some(summary) = self.candidates(&[], None)?.candidates.into_iter().find(|c| c.id == id) else {
            return Ok(None);
        };
        let mut mb_tracks = self.conn.prepare(
            "SELECT t.disc, t.position, t.track_mbid, t.recording_mbid, t.title, t.length_ms, f.path, f.duration_ms,
               t.evidence, t.conflict
             FROM candidate_mb_track t JOIN file f ON f.id = t.file WHERE t.release = ?1 ORDER BY t.disc, t.position",
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT id, tier, release_mbid, group_mbid, title, artist, date, country, format, catalog_number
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
            editions.push(CandidateEdition {
                tier: tier(&r.get::<_, String>(1)?)?,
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
        let free = self.update(|s| {
            let free = !s.running;
            if free {
                *s = MatchStatus { running: true, ..MatchStatus::default() };
            }
            free
        });
        if free {
            let me = self.clone();
            std::thread::spawn(move || {
                let result = std::panic::catch_unwind(|| me.run()).unwrap_or_else(|_| bail!("the match crashed"));
                me.update(|s| match result {
                    Ok(done) => *s = done,
                    Err(e) => *s = MatchStatus { failure: Some(format!("{e:#}")), ..MatchStatus::default() },
                });
            });
        }
        free
    }

    fn run(&self) -> Result<MatchStatus> {
        let mut c = Collection::open(&self.db)?;
        let mut mb = self.mb.open()?;
        let (seen, files) = c.match_input()?;
        let ids = matching::ids(&files);
        let data: Data = mb.data(&ids)?;
        let all = matching::candidates(&files, &data);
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
