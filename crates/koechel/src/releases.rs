//! The releases of the collection (D38), kept in `collection.yaml`:
//! identified from a candidate, then added to the music database.

use std::collections::{HashMap, HashSet};

use koechel_api::{CollectionRelease, ReleaseState};

use anyhow::Result;

use crate::collection::Collection;
use crate::collection_file::Release;

/// Why a request about the collection's releases is refused.
#[derive(Debug)]
pub enum Refused {
    NotFound(String),
    Invalid(String),
    /// It contradicts what is decided already.
    Conflict(String),
}

/// Title and artist by release MBID.
pub(crate) type Names = HashMap<String, (String, String)>;

fn summary(r: &Release, names: &Names, searchable: &HashSet<String>) -> CollectionRelease {
    let name = names.get(&r.mbid);
    CollectionRelease {
        release_id: r.mbid.clone(),
        title: name.map(|n| n.0.clone()),
        artist: name.map(|n| n.1.clone()),
        state: r.state,
        searchable: searchable.contains(&r.mbid),
        files: r.files.len() as u64,
    }
}

impl Collection {
    fn names(&self) -> Result<Names> {
        let mut stmt = self.conn.prepare("SELECT mbid, title, artist FROM release_name")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Remember the title and artist of releases.
    pub(crate) fn set_names(&mut self, names: &Names) -> Result<()> {
        let tx = crate::collection::write(&mut self.conn)?;
        {
            let mut stmt = tx.prepare("INSERT OR REPLACE INTO release_name (mbid, title, artist) VALUES (?1, ?2, ?3)")?;
            for (mbid, (title, artist)) in names {
                stmt.execute([mbid, title, artist])?;
            }
        }
        Ok(tx.commit()?)
    }

    /// The collection's releases whose names are unknown.
    pub(crate) fn unnamed(&self) -> Result<Vec<String>> {
        let names = self.names()?;
        Ok(self.decisions.releases.iter().filter(|r| !names.contains_key(&r.mbid)).map(|r| r.mbid.clone()).collect())
    }

    /// The releases, those in `searchable` marked so.
    pub fn releases(&self, searchable: &HashSet<String>) -> Result<Vec<CollectionRelease>> {
        let names = self.names()?;
        Ok(self.decisions.releases.iter().map(|r| summary(r, &names, searchable)).collect())
    }

    /// Link the files of candidate `id` to its edition `release`, as the
    /// candidate maps them.
    pub fn identify(&mut self, id: i64, release: &str) -> Result<std::result::Result<CollectionRelease, Refused>> {
        let Some(c) = self.candidate(id)? else {
            return Ok(Err(Refused::NotFound(format!("no candidate with id {id}"))));
        };
        let Some(e) = c.editions.into_iter().find(|e| e.release_id == release) else {
            return Ok(Err(Refused::Invalid(format!("release {release} is not an edition of candidate {id}"))));
        };
        let files = e.mb_tracks.into_iter().map(|t| (t.file, t.mb_track_id)).collect();
        let new = Release { mbid: e.release_id, state: ReleaseState::Identified, files };
        let names = Names::from([(new.mbid.clone(), (e.title, e.artist))]);
        let decided = self.decide(|d| {
            if d.releases.iter().any(|r| r.mbid == new.mbid) {
                return Err(format!("release {} is in the collection already", new.mbid));
            }
            if let Some((f, r)) = new.files.keys().find_map(|f| Some((f, d.release_of(f)?))) {
                return Err(format!("{f} is identified as part of release {} already", r.mbid));
            }
            d.releases.push(new.clone());
            Ok(summary(&new, &names, &HashSet::new()))
        })?;
        if decided.is_ok() {
            self.set_names(&names)?;
        }
        Ok(decided.map_err(Refused::Conflict))
    }

    /// Mark releases added, all or none; added ones stay so.
    pub fn add(
        &mut self,
        releases: &[String],
        searchable: &HashSet<String>,
    ) -> Result<std::result::Result<Vec<CollectionRelease>, Refused>> {
        if let Some(m) = releases.iter().find(|m| !self.decisions.releases.iter().any(|r| &r.mbid == *m)) {
            return Ok(Err(Refused::NotFound(format!("no release {m} in the collection"))));
        }
        let names = self.names()?;
        let decided = self.decide(|d| {
            let mut out = vec![];
            for m in releases {
                let r = d.releases.iter_mut().find(|r| &r.mbid == m).ok_or("a release was removed meanwhile")?;
                r.state = ReleaseState::Added;
                out.push(summary(r, &names, searchable));
            }
            Ok(out)
        })?;
        Ok(decided.map_err(Refused::NotFound))
    }
}
