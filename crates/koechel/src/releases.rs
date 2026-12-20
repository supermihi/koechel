//! The releases of the collection (D38), kept in `collection.yaml`:
//! identified from a candidate, then added to the music database.

use std::collections::HashSet;

use koechel_api::{CollectionRelease, ReleaseState};

use anyhow::Result;

use crate::collection::Collection;
use crate::collection_file::{Release, Track};

/// Why a request about the collection's releases is refused.
#[derive(Debug)]
pub enum Refused {
    NotFound(String),
    Invalid(String),
    /// It contradicts what is decided already.
    Conflict(String),
}

fn summary(r: &Release, searchable: &HashSet<String>) -> CollectionRelease {
    CollectionRelease {
        release_id: r.mbid.clone(),
        title: r.title.clone(),
        artist: r.artist.clone(),
        state: r.state,
        searchable: searchable.contains(&r.mbid),
        files: r.tracks.len() as u64,
    }
}

impl Collection {
    /// The releases, those in `searchable` marked so.
    pub fn releases(&self, searchable: &HashSet<String>) -> Result<Vec<CollectionRelease>> {
        Ok(self.decisions.releases.iter().map(|r| summary(r, searchable)).collect())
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
        let tracks: Vec<Track> = e
            .mb_tracks
            .into_iter()
            .map(|t| Track {
                disc: t.disc,
                position: t.position,
                mb_track: t.mb_track_id,
                mb_recording: t.mb_recording_id,
                file: t.file,
            })
            .collect();
        let new = Release { mbid: e.release_id, title: e.title, artist: e.artist, state: ReleaseState::Identified, tracks };
        let decided = self.decide(|d| {
            if d.releases.iter().any(|r| r.mbid == new.mbid) {
                return Err(format!("release {} is in the collection already", new.mbid));
            }
            if let Some((t, r)) = new.tracks.iter().find_map(|t| Some((t, d.release_of(&t.file)?))) {
                return Err(format!("{} is identified as part of release {} already", t.file, r.mbid));
            }
            d.releases.push(new.clone());
            Ok(summary(&new, &HashSet::new()))
        })?;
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
        let decided = self.decide(|d| {
            let mut out = vec![];
            for m in releases {
                let r = d.releases.iter_mut().find(|r| &r.mbid == m).ok_or("a release was removed meanwhile")?;
                r.state = ReleaseState::Added;
                out.push(summary(r, searchable));
            }
            Ok(out)
        })?;
        Ok(decided.map_err(Refused::NotFound))
    }
}
