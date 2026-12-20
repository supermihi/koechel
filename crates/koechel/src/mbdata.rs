//! What matching (D43) reads from MusicBrainz: [`Data`], either loaded from
//! the mirror or from an extract recorded for tests.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use postgres::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub enum Source {
    /// URL of the mirror's database.
    Mirror(String),
    /// JSON file written by [`record`].
    Extract(PathBuf),
}

/// The IDs found in tags.
#[derive(Debug, Default)]
pub struct Ids {
    pub releases: BTreeSet<String>,
    pub mb_tracks: BTreeSet<String>,
    pub mb_recordings: BTreeSet<String>,
    pub discs: BTreeSet<String>,
}

/// Entities are addressed by row ID. `releases` has all those that a known ID
/// leads to, in full.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Data {
    /// MBID → ID, also for merged MBIDs. Unknown MBIDs are missing.
    pub release_ids: BTreeMap<String, i32>,
    pub mb_track_ids: BTreeMap<String, i32>,
    pub mb_recording_ids: BTreeMap<String, i32>,
    /// Disc ID (CDDB or MB) → medium and MB track count of the disc.
    pub discs: BTreeMap<String, Vec<(i32, i32)>>,
    pub releases: BTreeMap<i32, Vec<MbTrack>>,
}

/// An audio MB track: data MB tracks and video media are left out.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MbTrack {
    pub id: i32,
    pub medium: i32,
    pub disc: i32,
    pub position: i32,
    pub mb_recording: i32,
    pub length_ms: Option<i32>,
}

/// What is shown of a release.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Details {
    pub mbid: String,
    pub group_mbid: String,
    pub title: String,
    pub artist: String,
    pub date: Option<String>,
    pub country: Option<String>,
    pub format: Option<String>,
    pub catalog_number: Option<String>,
    /// MB track ID → MBIDs of the MB track and the MB recording, title.
    pub mb_tracks: BTreeMap<i32, (String, String, String)>,
}

#[derive(Serialize, Deserialize)]
pub struct Extract {
    data: Data,
    details: BTreeMap<i32, Details>,
}

impl Source {
    pub fn open(&self) -> Result<Reader> {
        Ok(match self {
            Source::Mirror(url) => Reader::Mirror(Box::new(crate::mirror::connect(url)?)),
            Source::Extract(path) => Reader::Extract(serde_json::from_slice(
                &std::fs::read(path).with_context(|| format!("reading {}", path.display()))?,
            )?),
        })
    }
}

pub enum Reader {
    Mirror(Box<Client>),
    Extract(Extract),
}

impl Reader {
    /// An extract may contain more than asked for.
    pub fn data(&mut self, ids: &Ids) -> Result<Data> {
        match self {
            Reader::Mirror(c) => load(c, ids, None),
            Reader::Extract(e) => Ok(std::mem::take(&mut e.data)),
        }
    }

    /// Title and artist of releases by MBID; unknown ones are missing.
    pub fn names(&mut self, mbids: &BTreeSet<String>) -> Result<BTreeMap<String, (String, String)>> {
        match self {
            Reader::Mirror(c) => {
                let ids = load_ids(c, "release", mbids)?;
                let wanted: Vec<i32> = ids.values().copied().collect();
                let sql = "SELECT r.id, r.name::text, ac.name::text FROM musicbrainz.release r
                     JOIN musicbrainz.artist_credit ac ON ac.id = r.artist_credit WHERE r.id = ANY($1)";
                let by_id: BTreeMap<i32, (String, String)> =
                    c.query(sql, &[&wanted])?.iter().map(|r| (r.get(0), (r.get(1), r.get(2)))).collect();
                Ok(ids.into_iter().filter_map(|(m, id)| Some((m, by_id.get(&id)?.clone()))).collect())
            }
            Reader::Extract(e) => Ok(e
                .details
                .values()
                .filter(|d| mbids.contains(&d.mbid))
                .map(|d| (d.mbid.clone(), (d.title.clone(), d.artist.clone())))
                .collect()),
        }
    }

    pub fn details(&mut self, releases: &BTreeSet<i32>) -> Result<BTreeMap<i32, Details>> {
        match self {
            Reader::Mirror(c) => load_details(c, releases),
            Reader::Extract(e) => Ok(std::mem::take(&mut e.details)),
        }
    }
}

fn load_ids(c: &mut Client, table: &str, mbids: &BTreeSet<String>) -> Result<BTreeMap<String, i32>> {
    let mbids: Vec<&String> = mbids.iter().collect();
    let sql = format!(
        "SELECT gid::text, id FROM musicbrainz.{table} WHERE gid = ANY($1::text[]::uuid[])
         UNION SELECT gid::text, new_id FROM musicbrainz.{table}_gid_redirect WHERE gid = ANY($1::text[]::uuid[])"
    );
    Ok(c.query(&sql, &[&mbids])?.iter().map(|r| (r.get(0), r.get(1))).collect())
}

/// `only`: leave out all other releases.
fn load(c: &mut Client, ids: &Ids, only: Option<&BTreeSet<i32>>) -> Result<Data> {
    let mut data = Data {
        release_ids: load_ids(c, "release", &ids.releases)?,
        mb_track_ids: load_ids(c, "track", &ids.mb_tracks)?,
        mb_recording_ids: load_ids(c, "recording", &ids.mb_recordings)?,
        ..Data::default()
    };
    let discs: Vec<&String> = ids.discs.iter().collect();
    let sql = "SELECT DISTINCT i.id, mc.medium, ct.track_count, m.release
         FROM (SELECT id, freedb_id::text AS disc FROM musicbrainz.cdtoc WHERE freedb_id = ANY($1::text[]::bpchar[])
               UNION SELECT id, discid::text FROM musicbrainz.cdtoc WHERE discid = ANY($1::text[]::bpchar[])) i (cdtoc, id)
         JOIN musicbrainz.cdtoc ct ON ct.id = i.cdtoc
         JOIN musicbrainz.medium_cdtoc mc ON mc.cdtoc = ct.id
         JOIN musicbrainz.medium m ON m.id = mc.medium";
    let mut releases: BTreeSet<i32> = data.release_ids.values().copied().collect();
    for r in c.query(sql, &[&discs])? {
        let release: i32 = r.get(3);
        if only.is_none_or(|o| o.contains(&release)) {
            data.discs.entry(r.get(0)).or_default().push((r.get(1), r.get(2)));
            releases.insert(release);
        }
    }
    let mb_recordings: Vec<i32> = data.mb_recording_ids.values().copied().collect();
    let mb_tracks: Vec<i32> = data.mb_track_ids.values().copied().collect();
    let sql = "SELECT DISTINCT m.release FROM musicbrainz.track t JOIN musicbrainz.medium m ON m.id = t.medium
         WHERE t.recording = ANY($1) OR t.id = ANY($2)";
    releases.extend(c.query(sql, &[&mb_recordings, &mb_tracks])?.iter().map(|r| r.get::<_, i32>(0)));
    if let Some(o) = only {
        releases.retain(|r| o.contains(r));
    }
    let wanted: Vec<i32> = releases.into_iter().collect();
    let sql = "SELECT m.release, t.id, m.id, m.position, t.position, t.recording, t.length
         FROM musicbrainz.track t
         JOIN musicbrainz.medium m ON m.id = t.medium
         JOIN musicbrainz.recording rec ON rec.id = t.recording
         LEFT JOIN musicbrainz.medium_format f ON f.id = m.format
         WHERE m.release = ANY($1) AND NOT t.is_data_track AND NOT rec.video
           AND (coalesce(f.name, '') ~* 'dvd-?audio'
             OR coalesce(f.name, '') !~* '(dvd|blu-ray|vhs|vhd|vcd|laserdisc|betamax|betacam|ced$|umd)')
         ORDER BY m.release, m.position, t.position";
    for r in c.query(sql, &[&wanted])? {
        data.releases.entry(r.get(0)).or_default().push(MbTrack {
            id: r.get(1),
            medium: r.get(2),
            disc: r.get(3),
            position: r.get(4),
            mb_recording: r.get(5),
            length_ms: r.get(6),
        });
    }
    Ok(data)
}

fn load_details(c: &mut Client, releases: &BTreeSet<i32>) -> Result<BTreeMap<i32, Details>> {
    let wanted: Vec<i32> = releases.iter().copied().collect();
    let sql = "SELECT r.id, r.gid::text, g.gid::text, r.name::text, ac.name::text, e.date, e.country,
           (SELECT string_agg(x.s, ' + ' ORDER BY x.p) FROM (
              SELECT min(m.position) AS p,
                CASE WHEN count(*) > 1 THEN count(*) || '×' ELSE '' END || coalesce(f.name, '?') AS s
              FROM musicbrainz.medium m LEFT JOIN musicbrainz.medium_format f ON f.id = m.format
              WHERE m.release = r.id GROUP BY f.name) x),
           (SELECT string_agg(DISTINCT l.catalog_number, ', ') FROM musicbrainz.release_label l WHERE l.release = r.id)
         FROM musicbrainz.release r
         JOIN musicbrainz.release_group g ON g.id = r.release_group
         JOIN musicbrainz.artist_credit ac ON ac.id = r.artist_credit
         LEFT JOIN LATERAL (
           SELECT nullif(concat_ws('-', v.date_year, lpad(v.date_month::text, 2, '0'), lpad(v.date_day::text, 2, '0')), '') AS date,
             a.name::text AS country
           FROM musicbrainz.release_event v LEFT JOIN musicbrainz.area a ON a.id = v.country
           WHERE v.release = r.id ORDER BY v.date_year, v.date_month, v.date_day, a.name LIMIT 1) e ON true
         WHERE r.id = ANY($1)";
    let mut all: BTreeMap<i32, Details> = c
        .query(sql, &[&wanted])?
        .iter()
        .map(|r| {
            let d = Details {
                mbid: r.get(1),
                group_mbid: r.get(2),
                title: r.get(3),
                artist: r.get(4),
                date: r.get(5),
                country: r.get(6),
                format: r.get(7),
                catalog_number: r.get(8),
                mb_tracks: BTreeMap::new(),
            };
            (r.get(0), d)
        })
        .collect();
    let sql = "SELECT m.release, t.id, t.gid::text, rec.gid::text, t.name::text
         FROM musicbrainz.track t JOIN musicbrainz.medium m ON m.id = t.medium
         JOIN musicbrainz.recording rec ON rec.id = t.recording WHERE m.release = ANY($1)";
    for r in c.query(sql, &[&wanted])? {
        if let Some(d) = all.get_mut(&r.get(0)) {
            d.mb_tracks.insert(r.get(1), (r.get(2), r.get(3), r.get(4)));
        }
    }
    Ok(all)
}

/// Record an extract of the mirror: all about these releases, as if there were
/// no others.
pub fn record(url: &str, mbids: &BTreeSet<String>, to: &Path) -> Result<()> {
    let mut c = crate::mirror::connect(url)?;
    let releases = load_ids(&mut c, "release", mbids)?;
    anyhow::ensure!(releases.len() == mbids.len(), "unknown releases");
    let only: BTreeSet<i32> = releases.values().copied().collect();
    let wanted: Vec<i32> = only.iter().copied().collect();
    let mut texts = |sql: &str| -> Result<BTreeSet<String>> {
        Ok(c.query(sql, &[&wanted])?.iter().map(|r| r.get(0)).collect())
    };
    let of = "FROM musicbrainz.track t JOIN musicbrainz.medium m ON m.id = t.medium";
    let ids = Ids {
        releases: mbids.clone(),
        mb_tracks: texts(&format!("SELECT t.gid::text {of} WHERE m.release = ANY($1)"))?,
        mb_recordings: texts(&format!(
            "SELECT r.gid::text {of} JOIN musicbrainz.recording r ON r.id = t.recording WHERE m.release = ANY($1)
             UNION SELECT r.gid::text {of} JOIN musicbrainz.recording_gid_redirect r ON r.new_id = t.recording
             WHERE m.release = ANY($1)"
        ))?,
        discs: texts(
            "SELECT unnest(ARRAY[ct.freedb_id::text, ct.discid::text]) FROM musicbrainz.cdtoc ct
             JOIN musicbrainz.medium_cdtoc mc ON mc.cdtoc = ct.id JOIN musicbrainz.medium m ON m.id = mc.medium
             WHERE m.release = ANY($1)",
        )?,
    };
    let extract = Extract { data: load(&mut c, &ids, Some(&only))?, details: load_details(&mut c, &only)? };
    let mut json = serde_json::to_string_pretty(&extract)?;
    json.push('\n');
    std::fs::write(to, json).with_context(|| format!("writing {}", to.display()))
}

/// The releases of an extract.
pub fn recorded_releases(path: &Path) -> Result<BTreeSet<String>> {
    match Source::Extract(path.to_path_buf()).open()? {
        Reader::Extract(e) => Ok(e.details.into_values().map(|d| d.mbid).collect()),
        Reader::Mirror(_) => unreachable!(),
    }
}
