//! The releases of the collection (D38), kept in `collection.yaml`: matched
//! by confirming a candidate, then approved for fetch and projection.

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

fn summary(r: &Release) -> CollectionRelease {
    CollectionRelease {
        release_id: r.mbid.clone(),
        title: r.title.clone(),
        artist: r.artist.clone(),
        state: r.state,
        files: r.tracks.len() as u64,
    }
}

impl Collection {
    pub fn releases(&self) -> Result<Vec<CollectionRelease>> {
        Ok(self.decisions.releases.iter().map(summary).collect())
    }

    /// Match the files of candidate `id` to its edition `release`, as the
    /// candidate maps them.
    pub fn confirm(&mut self, id: i64, release: &str) -> Result<std::result::Result<CollectionRelease, Refused>> {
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
        let new = Release { mbid: e.release_id, title: e.title, artist: e.artist, state: ReleaseState::Matched, tracks };
        let decided = self.decide(|d| {
            if d.releases.iter().any(|r| r.mbid == new.mbid) {
                return Err(format!("release {} is in the collection already", new.mbid));
            }
            if let Some((t, r)) = new.tracks.iter().find_map(|t| Some((t, d.release_of(&t.file)?))) {
                return Err(format!("{} is matched to release {} already", t.file, r.mbid));
            }
            d.releases.push(new.clone());
            Ok(summary(&new))
        })?;
        Ok(decided.map_err(Refused::Conflict))
    }

    /// Approve a matched release; an approved one stays so.
    pub fn approve(&mut self, release: &str) -> Result<std::result::Result<CollectionRelease, Refused>> {
        if !self.decisions.releases.iter().any(|r| r.mbid == release) {
            return Ok(Err(Refused::NotFound(format!("no release {release} in the collection"))));
        }
        let decided = self.decide(|d| {
            let r = d.releases.iter_mut().find(|r| r.mbid == release).ok_or("the release was removed meanwhile")?;
            r.state = ReleaseState::Approved;
            Ok(summary(r))
        })?;
        Ok(decided.map_err(Refused::NotFound))
    }
}
