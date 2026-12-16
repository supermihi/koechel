//! Front covers from the Cover Art Archive (D55): which image is an album's,
//! and downloading the chosen images into a directory, from which the server
//! delivers them.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};

use crate::mb;
use crate::snapshot::Snapshot;

/// The sizes of the thumbnails that are downloaded and served, in pixels.
pub const SIZES: [u32; 2] = [250, 500];

/// Where covers are kept unless told otherwise: `koechel/covers` in the
/// user's cache directory.
pub fn default_dir() -> Option<PathBuf> {
    let cache = match std::env::var_os("XDG_CACHE_HOME").filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".cache"),
    };
    Some(cache.join("koechel/covers"))
}

/// The file of image `id` at `size` in the directory `dir`.
pub fn file(dir: &Path, id: i64, size: u32) -> PathBuf {
    dir.join(format!("{id}-{size}.jpg"))
}

/// The cover of an album, given its owned releases: the front of the
/// earliest one that has one, else the release group's.
pub fn choose(owned: &[&mb::Release]) -> Option<mb::Cover> {
    let mut owned = owned.to_vec();
    owned.sort_by_key(|r| {
        let date = r.date();
        (date.is_none(), date, &r.mbid)
    });
    owned
        .iter()
        .find_map(|r| r.front_cover.map(|id| mb::Cover { release: r.mbid.clone(), id }))
        .or_else(|| owned.first()?.release_group.cover.clone())
}

#[derive(Debug, Default)]
pub struct Downloaded {
    /// Images downloaded now.
    pub new: usize,
    /// Images that were there already.
    pub present: usize,
    /// Images that could not be downloaded.
    pub failed: usize,
}

/// Download the thumbnails of the covers of the snapshot's albums into `dir`,
/// as far as they are not there. Reports each download on stderr as it goes,
/// with `verbose` also the images that are there; one that fails does not
/// stop the others.
pub fn download(snapshot: &Snapshot, dir: &Path, verbose: bool) -> Result<Downloaded> {
    let releases: BTreeMap<String, mb::Release> = snapshot
        .entities("release")?
        .into_iter()
        .map(|(id, v)| Ok((id, serde_json::from_value(v)?)))
        .collect::<Result<_>>()?;
    let mut albums: BTreeMap<&str, Vec<&mb::Release>> = BTreeMap::new();
    for r in releases.values() {
        albums.entry(&r.release_group.mbid).or_default().push(r);
    }
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent("koechel")
        .build()
        .into();
    let chosen: Vec<_> = albums.values().filter_map(|owned| Some((owned, choose(owned)?))).collect();
    let total = chosen.len() * SIZES.len();
    let width = total.to_string().len();
    let mut out = Downloaded::default();
    for (owned, cover) in chosen {
        let title = &owned[0].release_group.name;
        for size in SIZES {
            let n = out.new + out.present + out.failed + 1;
            let label = format!("[{n:width$}/{total}] {title} ({size} px) …");
            let path = file(dir, cover.id, size);
            if path.exists() {
                out.present += 1;
                if verbose {
                    eprintln!("{label} already there");
                }
                continue;
            }
            // Before the request, so that a slow one shows what it waits for.
            eprint!("{label} ");
            let url = format!("https://coverartarchive.org/release/{}/{}-{size}.jpg", cover.release, cover.id);
            let image = agent.get(&url).call().and_then(|mut res| res.body_mut().read_to_vec());
            match image {
                Ok(bytes) => {
                    // Renamed into place, so that a file that exists is complete.
                    let partial = path.with_extension("partial");
                    fs::write(&partial, bytes)
                        .and_then(|()| fs::rename(&partial, &path))
                        .with_context(|| format!("writing {}", path.display()))?;
                    out.new += 1;
                    eprintln!("downloaded");
                }
                Err(e) => {
                    out.failed += 1;
                    eprintln!("failed\n    {url}: {e}");
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(mbid: &str, date: &str, front: Option<i64>) -> mb::Release {
        serde_json::from_value(serde_json::json!({
            "mbid": mbid, "name": "", "front_cover": front,
            "events": [{ "date": date }],
            "release_group": { "mbid": "g", "name": "", "cover": { "release": "other", "id": 9 } },
        }))
        .unwrap()
    }

    fn chosen(owned: &[&mb::Release]) -> Option<i64> {
        choose(owned).map(|c| c.id)
    }

    #[test]
    fn the_earliest_owned_release_with_a_front() {
        let (cd, remaster) = (release("b", "1987", Some(1)), release("a", "2009", Some(2)));
        assert_eq!(chosen(&[&remaster, &cd]), Some(1));
        assert_eq!(chosen(&[&release("b", "1987", None), &remaster]), Some(2));
    }

    #[test]
    fn the_release_groups_if_no_owned_release_has_one() {
        assert_eq!(chosen(&[&release("a", "1987", None)]), Some(9));
    }
}
