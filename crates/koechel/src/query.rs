//! The query engine: stateless requests in, complete results out (see the
//! search model in docs/reference/search.md). Only the HTTP API (`serve`) calls it: every
//! client goes through the API (D27). The request/response types live in the
//! `koechel-api` crate.
//!
//! Results and suggestions run on the `path` bridge table (D15): a result
//! matches a pill iff a qualifying path leads to it from the pill's entity, a
//! free-text word iff one does from an entity with a matching name (D15), and
//! suggestions are the entities with a path to a matching result, so picking
//! one always leaves a result.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use crate::grouping::{self, Matches};
use crate::project;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params_from_iter};

pub use koechel_api::{
    AlbumDetail, AlbumRef, AlbumRow, ArtistDetail, ArtistKind, ArtistRef, Credit, Entity, EntityKind, RecordingDetail, RecordingTrack,
    RecordingRow, Pill, Query, Results, Role, RoleCount, Suggestion, WorkDetail, WorkRef, WorkRow,
};

/// SQL for the id of the release whose tracklist is the album's: its
/// earliest owned one. `album` is the SQL expression for the album's id.
fn tracklist_release(album: &str) -> String {
    format!("(SELECT id FROM release WHERE album = {album} ORDER BY date IS NULL, date, id LIMIT 1)")
}

pub struct Engine {
    conn: Connection,
}

impl Engine {
    pub fn open(db_path: &Path) -> Result<Self> {
        let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .with_context(|| format!("opening {}", db_path.display()))?;
        Ok(Self { conn })
    }

    /// SQL common table expressions with their parameters: `w0`, `w1`, …
    /// `(kind, id)`, the entities with a name matching each of the free
    /// `words` (folded, see [`project::words`]), and `m(kind, id)`, the results
    /// matching the pills and all words. Callers write
    /// `WITH {ctes} SELECT … FROM m`.
    fn matching<S: AsRef<str>>(pills: &[Pill], words: &[S]) -> (String, Vec<String>) {
        let mut ctes = String::new();
        let mut params = vec![];
        for (i, w) in words.iter().enumerate() {
            ctes.push_str(&format!(
                "w{i}(kind, id) AS (SELECT DISTINCT entity_kind, entity_id FROM name_fts WHERE name_fts MATCH ?), "
            ));
            params.push(project::fts_query(&[w]));
        }
        let mut sql = String::from("SELECT r.kind, r.id FROM result r WHERE true");
        for pill in pills {
            let (kind, id) = (pill.kind().as_str(), pill.id());
            sql.push_str(
                " AND EXISTS (SELECT 1 FROM path a WHERE a.result_kind = r.kind AND a.result_id = r.id
                  AND a.term_kind = ? AND a.term_id = ?)",
            );
            params.push(kind.to_string());
            params.push(id.to_string());
        }
        for i in 0..words.len() {
            sql.push_str(&format!(
                " AND EXISTS (SELECT 1 FROM path a JOIN w{i} h ON h.kind = a.term_kind AND h.id = a.term_id
                               WHERE a.result_kind = r.kind AND a.result_id = r.id)"
            ));
        }
        (format!("{ctes}m(kind, id) AS ({sql})"), params)
    }

    /// Display name of an entity of the table `artist` or `work`, if it exists.
    fn display_name(&self, table: &str, id: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(&format!("SELECT display_name FROM {table} WHERE id = ?1"), [id], |r| r.get(0))
            .optional()?)
    }

    /// Other names of an entity of kind `kind`, sorted.
    fn other_names(&self, kind: &str, id: &str, display: &str) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT name FROM name WHERE entity_kind = ?1 AND entity_id = ?2 AND name <> ?3 ORDER BY name",
        )?;
        Ok(stmt.query_map((kind, id, display), |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn artist(&self, id: &str) -> Result<Option<ArtistDetail>> {
        let row: Option<(String, String, u32)> = self
            .conn
            .query_row(
                "SELECT display_name, kind, (SELECT count(*) FROM album_artist WHERE artist = ?1) FROM artist WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((name, kind, albums)) = row else { return Ok(None) };
        let kind = match kind.as_str() {
            "person" => ArtistKind::Person,
            "group" => ArtistKind::Group,
            "orchestra" => ArtistKind::Orchestra,
            "choir" => ArtistKind::Choir,
            _ => ArtistKind::Other,
        };
        let mut stmt = self.conn.prepare_cached(
            "SELECT c.role, count(*), count(DISTINCT r.work), sum(r.length_ms)
               FROM (SELECT DISTINCT role, subject_id FROM credit WHERE artist = ?1 AND subject_kind = 'recording') c
               JOIN recording r ON r.id = c.subject_id
              GROUP BY c.role",
        )?;
        let mut roles: Vec<RoleCount> = stmt
            .query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .filter_map(|(role, recordings, works, length_ms)| {
                Role::ALL.into_iter().find(|r| r.as_str() == role).map(|role| RoleCount { role, recordings, works, length_ms })
            })
            .collect();
        roles.sort_by_key(|r| (std::cmp::Reverse(r.recordings), r.role));
        let names = self.other_names("artist", id, &name)?;
        Ok(Some(ArtistDetail { id: id.to_string(), name, kind, names, roles, albums }))
    }

    pub fn work(&self, id: &str) -> Result<Option<WorkDetail>> {
        let Some(name) = self.display_name("work", id)? else { return Ok(None) };
        let refs = |sql: &str| -> Result<Vec<WorkRef>> {
            let mut stmt = self.conn.prepare_cached(sql)?;
            Ok(stmt
                .query_map([id], |r| Ok(WorkRef { id: r.get(0)?, title: r.get(1)? }))?
                .collect::<rusqlite::Result<_>>()?)
        };
        let parents = refs(
            "SELECT w.id, w.display_name FROM work_closure c JOIN work w ON w.id = c.ancestor
              WHERE c.descendant = ?1 AND c.depth > 0 ORDER BY c.depth DESC, w.display_name",
        )?;
        let parts = refs(
            "SELECT w.id, w.display_name FROM work_part p JOIN work w ON w.id = p.child
              WHERE p.parent = ?1 ORDER BY w.display_name",
        )?;
        let (recordings, length_ms) = self.conn.query_row(
            "SELECT count(*), sum(r.length_ms) FROM path p JOIN recording r ON r.id = p.result_id
              WHERE p.term_kind = 'work' AND p.term_id = ?1 AND p.result_kind = 'recording'",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(Some(WorkDetail {
            id: id.to_string(),
            composers: self.work_composers(id)?,
            composer_first: self.composer_first(id)?,
            names: self.other_names("work", id, &name)?,
            name,
            parents,
            parts,
            recordings,
            length_ms,
        }))
    }

    /// Suggestion list completing the trailing words of the query's text:
    /// entities matching the last k words together, consistent with the
    /// pills and the other words, for k from all words down to 1; an entity
    /// is listed once, for its largest k.
    pub fn suggest(&self, query: &Query) -> Result<Vec<Suggestion>> {
        let text = query.text.as_deref().unwrap_or("");
        let words = project::words(text);
        let folded: Vec<&str> = words.iter().map(|(_, w)| w.as_str()).collect();
        let mut out: Vec<Suggestion> = vec![];
        for k in (1..=words.len()).rev() {
            let split = words.len() - k;
            let (ctes, mut params) = Self::matching(&query.pills, &folded[..split]);
            let sql = format!(
                "WITH {ctes},
                      hit(kind, id) AS (SELECT DISTINCT entity_kind, entity_id FROM name_fts WHERE name_fts MATCH ?)
                 SELECT a.term_kind, a.term_id, count(*) AS n,
                        coalesce((SELECT display_name FROM artist WHERE id = a.term_id AND a.term_kind = 'artist'),
                                 (SELECT display_name FROM work WHERE id = a.term_id AND a.term_kind = 'work'),
                                 (SELECT title FROM album WHERE id = a.term_id AND a.term_kind = 'album')) AS name,
                        -- Side-only matches rank below main credits (D32): an
                        -- artist matches as main if it has a non-side credit on
                        -- the result, is an album artist of it, or has a
                        -- non-side credit on a recording of the album.
                        max(a.term_kind <> 'artist'
                            OR EXISTS (SELECT 1 FROM credit c
                                        WHERE c.subject_kind = m.kind AND c.subject_id = m.id
                                          AND c.artist = a.term_id AND c.role <> 'side')
                            OR EXISTS (SELECT 1 FROM album_artist aa
                                        WHERE m.kind = 'album' AND aa.album = m.id AND aa.artist = a.term_id)
                            OR (m.kind = 'album' AND EXISTS (
                                  SELECT 1 FROM release rl
                                    JOIN mb_track t ON t.release = rl.id
                                    JOIN recording_track pr ON pr.track = t.track
                                    JOIN credit c ON c.subject_kind = 'recording' AND c.subject_id = pr.recording
                                   WHERE rl.album = m.id AND c.artist = a.term_id AND c.role <> 'side'))) AS main
                   FROM m JOIN path a ON a.result_kind = m.kind AND a.result_id = m.id
                   JOIN hit h ON h.kind = a.term_kind AND h.id = a.term_id
                  WHERE a.term_kind <> 'recording'
                    -- Side-only artists are not suggested (D32).
                    AND (a.term_kind <> 'artist'
                         OR EXISTS (SELECT 1 FROM credit c WHERE c.artist = a.term_id AND c.role <> 'side')
                         OR EXISTS (SELECT 1 FROM album_artist aa WHERE aa.artist = a.term_id))
                  GROUP BY a.term_kind, a.term_id
                  ORDER BY main DESC, n DESC, name"
            );
            params.push(project::fts_query(&folded[split..]));
            let remaining_text = text[..words[split].0].trim_end_matches(|c: char| !c.is_alphanumeric()).to_string();
            let mut stmt = self.conn.prepare(&sql)?;
            let rows = stmt.query_map(params_from_iter(&params), |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(3)?))
            })?;
            for row in rows {
                let (kind, id, name) = row?;
                let kind: EntityKind = kind.parse().map_err(anyhow::Error::msg)?;
                let pill = Pill::new(kind, id.clone()).with_context(|| format!("{} {id} is no pill", kind.as_str()))?;
                if query.pills.contains(&pill) || out.iter().any(|s| s.entity.pill() == pill) {
                    continue;
                }
                let entity = match pill {
                    Pill::Artist(_) => Entity::Artist(ArtistRef { id, name }),
                    Pill::Work(_) => Entity::Work(self.work_row(&id)?),
                    Pill::Album(_) => Entity::Album(self.album_row(&id)?),
                };
                out.push(Suggestion { entity, remaining_text: remaining_text.clone() });
            }
        }
        Ok(out)
    }

    /// The results of the query.
    pub fn results(&self, query: &Query) -> Result<Results> {
        let words: Vec<String> =
            project::words(query.text.as_deref().unwrap_or("")).into_iter().map(|(_, w)| w).collect();
        let (ctes, params) = Self::matching(&query.pills, &words);
        let mut stmt = self.conn.prepare(&format!("WITH {ctes} SELECT kind, id FROM m"))?;
        let ids: Vec<(String, String)> = stmt
            .query_map(params_from_iter(&params), |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut via = self.borrowed_via(&query.pills, &words)?;
        let mut m = Matches { recordings: vec![], albums: vec![], album_rows: HashMap::new() };
        for (kind, id) in ids {
            match kind.parse().map_err(anyhow::Error::msg)? {
                EntityKind::Album => {
                    m.album_rows.insert(id.clone(), self.album_row(&id)?);
                    m.albums.push(id);
                }
                EntityKind::Recording => {
                    let p = self.recording_match(&id, via.remove(&id).unwrap_or_default())?;
                    for a in &p.albums {
                        if !m.album_rows.contains_key(a) {
                            m.album_rows.insert(a.clone(), self.album_row(a)?);
                        }
                    }
                    m.recordings.push(p);
                }
                kind @ (EntityKind::Artist | EntityKind::Work) => anyhow::bail!("{} {id} is no result", kind.as_str()),
            }
        }
        Ok(grouping::build(&m, query))
    }

    fn recording_match(&self, id: &str, via: Vec<AlbumRef>) -> Result<grouping::Recording> {
        let (work, tracks): (Option<String>, u32) = self.conn.query_row(
            "SELECT work, (SELECT count(*) FROM recording_track WHERE recording = p.id) FROM recording p WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let work = work.map(|w| self.work_row(&w)).transpose()?;
        let mut stmt = self.conn.prepare_cached(
            "SELECT term_id FROM path WHERE result_kind = 'recording' AND result_id = ?1 AND term_kind = 'album'",
        )?;
        let albums = stmt.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        // By album, the first track: on the tracklist's release if there is one.
        let mut stmt = self.conn.prepare_cached(&format!(
            "SELECT rl.album, rl.id <> {} AS elsewhere, t.disc, t.position
               FROM recording_track pr
               JOIN mb_track t ON t.track = pr.track
               JOIN release rl ON rl.id = t.release
              WHERE pr.recording = ?1 ORDER BY elsewhere, t.disc, t.position",
            tracklist_release("rl.album")
        ))?;
        let mut positions = HashMap::new();
        for row in stmt.query_map([id], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))? {
            let (album, position) = row?;
            positions.entry(album).or_insert(position);
        }
        Ok(grouping::Recording { row: self.recording_row(id)?, work, albums, positions, tracks, via })
    }

    /// The matching recordings that borrow (D41): for some word, all
    /// qualifying paths come from albums. With these albums.
    fn borrowed_via<S: AsRef<str>>(&self, pills: &[Pill], words: &[S]) -> Result<HashMap<String, Vec<AlbumRef>>> {
        let mut out: HashMap<String, Vec<AlbumRef>> = HashMap::new();
        if words.is_empty() {
            return Ok(out);
        }
        let (ctes, params) = Self::matching(pills, words);
        let borrowed: Vec<String> = (0..words.len())
            .map(|i| {
                format!(
                    "SELECT m.id, al.id, al.title, al.cover
                       FROM m JOIN path a ON a.result_kind = m.kind AND a.result_id = m.id AND a.term_kind = 'album'
                       JOIN w{i} h ON h.kind = 'album' AND h.id = a.term_id
                       JOIN album al ON al.id = a.term_id
                      WHERE m.kind = 'recording'
                        AND NOT EXISTS (SELECT 1 FROM path b JOIN w{i} g ON g.kind = b.term_kind AND g.id = b.term_id
                                         WHERE b.result_kind = m.kind AND b.result_id = m.id AND b.term_kind <> 'album')"
                )
            })
            .collect();
        let sql = format!("WITH {ctes} {} ORDER BY 3, 2", borrowed.join(" UNION "));
        let mut stmt = self.conn.prepare(&sql)?;
        for row in stmt.query_map(params_from_iter(&params), |r| {
            Ok((r.get::<_, String>(0)?, AlbumRef { id: r.get(1)?, title: r.get(2)?, cover: r.get(3)? }))
        })? {
            let (recording, album) = row?;
            out.entry(recording).or_default().push(album);
        }
        Ok(out)
    }

    fn recording_row(&self, id: &str) -> Result<RecordingRow> {
        let (work, year, length_ms, work_id, count): (Option<String>, Option<i32>, Option<i64>, Option<String>, u32) = self.conn.query_row(
            "SELECT coalesce(w.display_name,
                             (SELECT rec.name FROM recording_track pr JOIN track rec ON rec.id = pr.track
                               WHERE pr.recording = p.id ORDER BY pr.ord LIMIT 1)),
                    p.year, p.length_ms, p.work,
                    (SELECT count(*) FROM recording_track WHERE recording = p.id)
               FROM recording p LEFT JOIN work w ON w.id = p.work WHERE p.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
        let work = work.unwrap_or_default();
        let composer_first = work_id.as_deref().map(|w| self.composer_first(w)).transpose()?.unwrap_or(false);
        // A single track says more than the row only if it is a part of
        // the work, not all of it: unless its works are just the
        // recording's work, or none (D53).
        let whole: bool = self.conn.prepare_cached(
            "SELECT count(rw.work) = 0 OR (count(rw.work) = 1 AND max(rw.work) IS ?2)
               FROM recording_track pr LEFT JOIN track_work rw ON rw.track = pr.track
              WHERE pr.recording = ?1",
        )?.query_row((id, &work_id), |r| r.get(0))?;
        let tracks = if count == 1 && whole { 0 } else { count };
        let mb_recording_id = if count == 1 {
            let mut stmt = self.conn.prepare_cached("SELECT track FROM recording_track WHERE recording = ?1")?;
            Some(stmt.query_row([id], |r| r.get(0))?)
        } else {
            None
        };
        let mut stmt = self.conn.prepare(
            "SELECT c.role, a.id, a.display_name, c.instrument FROM credit c JOIN artist a ON a.id = c.artist
              WHERE c.subject_kind = 'recording' AND c.subject_id = ?1 ORDER BY c.rowid",
        )?;
        let mut credits: Vec<Credit> = vec![];
        for row in stmt.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get::<_, Option<String>>(3)?)))? {
            let (role, id, name, instrument) = row?;
            let role: Role = role.parse().map_err(anyhow::Error::msg)?;
            let artist = ArtistRef { id, name };
            let i = match credits.iter().position(|c| c.role == role && c.artist == artist) {
                Some(i) => i,
                None => {
                    credits.push(Credit { artist, role, instruments: vec![] });
                    credits.len() - 1
                }
            };
            if let Some(name) = instrument.filter(|n| !credits[i].instruments.contains(n)) {
                credits[i].instruments.push(name);
            }
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT DISTINCT al.id, al.title, al.cover FROM recording_track pr
               JOIN mb_track t ON t.track = pr.track
               JOIN release rl ON rl.id = t.release
               JOIN album al ON al.id = rl.album
              WHERE pr.recording = ?1
              ORDER BY al.year IS NULL, al.year, al.title, al.id",
        )?;
        let owned_on = stmt
            .query_map([id], |r| Ok(AlbumRef { id: r.get(0)?, title: r.get(1)?, cover: r.get(2)? }))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(RecordingRow {
            id: id.to_string(),
            work,
            work_id,
            mb_recording_id,
            composer_first,
            credits,
            year,
            length_ms,
            owned_on,
            tracks,
        })
    }

    fn album_row(&self, id: &str) -> Result<AlbumRow> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT a.id, a.display_name FROM album_artist aa JOIN artist a ON a.id = aa.artist
              WHERE aa.album = ?1 ORDER BY aa.ord",
        )?;
        let artists = stmt
            .query_map([id], |r| Ok(ArtistRef { id: r.get(0)?, name: r.get(1)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(self.conn.query_row(
            "SELECT title, artist_credit, year, cover,
                    (SELECT count(*) FROM path WHERE term_kind = 'album' AND term_id = ?1 AND result_kind = 'recording'),
                    (SELECT sum(r.length_ms) FROM path p JOIN recording r ON r.id = p.result_id
                      WHERE p.term_kind = 'album' AND p.term_id = ?1 AND p.result_kind = 'recording')
               FROM album WHERE id = ?1",
            [id],
            |r| {
                Ok(AlbumRow {
                    id: id.to_string(),
                    title: r.get(0)?,
                    artist: r.get(1)?,
                    artists: artists.clone(),
                    year: r.get(2)?,
                    cover: r.get(3)?,
                    recordings: r.get(4)?,
                    length_ms: r.get(5)?,
                    owned_via: None,
                })
            },
        )?)
    }

    fn work_row(&self, id: &str) -> Result<WorkRow> {
        let title = self.display_name("work", id)?.with_context(|| format!("no work {id}"))?;
        Ok(WorkRow { id: id.to_string(), title, composers: self.work_composers(id)?, composer_first: self.composer_first(id)? })
    }

    fn composer_first(&self, work: &str) -> Result<bool> {
        let mut stmt = self.conn.prepare_cached("SELECT composer_first FROM work WHERE id = ?1")?;
        Ok(stmt.query_row([work], |r| r.get(0))?)
    }

    fn work_composers(&self, id: &str) -> Result<Vec<ArtistRef>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT a.id, a.display_name FROM credit c JOIN artist a ON a.id = c.artist
              WHERE c.subject_kind = 'work' AND c.subject_id = ?1 AND c.role = 'composer'
              GROUP BY a.id ORDER BY min(c.rowid)",
        )?;
        let composers = stmt.query_map([id], |r| Ok(ArtistRef { id: r.get(0)?, name: r.get(1)? }))?;
        Ok(composers.collect::<rusqlite::Result<_>>()?)
    }

    /// The album with id `id`, if any: summary and its recordings, in the
    /// order of its tracklist, then those only on other releases.
    pub fn album(&self, id: &str) -> Result<Option<AlbumDetail>> {
        let exists = self.conn.query_row("SELECT 1 FROM album WHERE id = ?1", [id], |_| Ok(())).optional()?;
        if exists.is_none() {
            return Ok(None);
        }
        let mut stmt = self.conn.prepare(&format!(
            "SELECT pr.recording, min(((rl.id <> {}) * 1000 + t.disc) * 100000 + t.position) AS place
               FROM release rl
               JOIN mb_track t ON t.release = rl.id
               JOIN recording_track pr ON pr.track = t.track
              WHERE rl.album = ?1
              GROUP BY pr.recording ORDER BY place, pr.recording",
            tracklist_release("?1")
        ))?;
        let ids: Vec<String> = stmt.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let recordings = ids.iter().map(|p| self.recording_row(p)).collect::<Result<_>>()?;
        Ok(Some(AlbumDetail { summary: self.album_row(id)?, recordings }))
    }

    /// The recording with id `id`, if any: summary and its tracks once
    /// each, titled by their works as seen from the recording's work (D12).
    pub fn recording(&self, id: &str) -> Result<Option<RecordingDetail>> {
        let work: Option<Option<String>> = self
            .conn
            .query_row("SELECT work FROM recording WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        let Some(work) = work else { return Ok(None) };
        Ok(Some(RecordingDetail { summary: self.recording_row(id)?, tracks: self.tracks(id, work.as_deref())? }))
    }

    /// The tracks of a recording of `work`, titled relative to it (D12).
    fn tracks(&self, id: &str, work: Option<&str>) -> Result<Vec<RecordingTrack>> {
        let mut recs = self.conn.prepare_cached(
            "SELECT rec.id, rec.name, rec.length_ms FROM recording_track pr
               JOIN track rec ON rec.id = pr.track
              WHERE pr.recording = ?1 ORDER BY pr.ord",
        )?;
        let recs: Vec<(String, String, Option<i64>)> =
            recs.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut works = self.conn.prepare_cached(
            "SELECT coalesce(c.relative_name, w.display_name) AS title, w.id, w.display_name
               FROM track_work rw
               JOIN work w ON w.id = rw.work
               LEFT JOIN work_closure c ON c.ancestor = ?2 AND c.descendant = rw.work
              WHERE rw.track = ?1 ORDER BY title",
        )?;
        let mut tracks = vec![];
        for (rec, name, length_ms) in recs {
            let (titles, refs): (Vec<String>, Vec<WorkRef>) = works
                .query_map((&rec, &work), |r| Ok((r.get(0)?, WorkRef { id: r.get(1)?, title: r.get(2)? })))?
                .collect::<rusqlite::Result<Vec<_>>>()?
                .into_iter()
                .unzip();
            let title = if titles.is_empty() { name } else { titles.join(" / ") };
            tracks.push(RecordingTrack { mb_recording_id: rec, works: refs, title, length_ms });
        }
        Ok(tracks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two recordings crediting artists named alike: Ann as soloist on both,
    /// Abe as side on the first and soloist on a third, Al only as side.
    fn suggested(pills: &[Pill]) -> Vec<String> {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("schema.sql")).unwrap();
        let credits = [
            ("r1", "Ann", "soloist"), ("r2", "Ann", "soloist"),
            ("r1", "Abe", "side"), ("r2", "Abe", "side"), ("r3", "Abe", "soloist"),
            ("r1", "Al", "side"), ("r2", "Al", "side"),
            ("r1", "Work", "soloist"), ("r2", "Work", "soloist"),
        ];
        for name in ["Ann", "Abe", "Al", "Work"] {
            conn.execute("INSERT INTO artist VALUES (?1, 'person', ?1)", [name]).unwrap();
            conn.execute("INSERT INTO name_fts VALUES (?1, 'artist', ?1)", [name]).unwrap();
        }
        for r in ["r1", "r2", "r3"] {
            conn.execute("INSERT INTO recording (id) VALUES (?1)", [r]).unwrap();
        }
        for (r, artist, role) in credits {
            conn.execute("INSERT INTO credit VALUES ('recording', ?1, ?2, ?3, NULL)", [r, artist, role]).unwrap();
            conn.execute("INSERT INTO path VALUES ('recording', ?1, 'artist', ?2)", [r, artist]).unwrap();
        }
        let query = Query { pills: pills.to_vec(), text: Some("a".into()), ..Query::default() };
        let suggestions = Engine { conn }.suggest(&query).unwrap();
        suggestions.into_iter().map(|s| s.entity.pill().id().to_string()).collect()
    }

    #[test]
    fn side_only_artists_are_not_suggested() {
        assert!(!suggested(&[]).contains(&"Al".to_string()));
    }

    #[test]
    fn matches_only_as_side_performer_rank_below_main_credits() {
        // Among the results with `Work`, Abe is only a side performer.
        assert_eq!(suggested(&[Pill::Artist("Work".into())]), ["Ann", "Abe"]);
    }
}
