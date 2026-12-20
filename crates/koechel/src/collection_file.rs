//! `collection.yaml` (D38): the user's decisions about the collection, the
//! source of `collection.sqlite` (P4). Read again by every
//! [`Collection::open`](crate::collection::Collection::open), so hand edits
//! take effect at once; written whole, by a rename.
//!
//! In the file, a path is relative to a root: `<root name>/<rest>`. In
//! memory ([`Decisions`]) it is absolute, as in the inventory.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use koechel_api::{ReleaseState, Root};
use serde::{Deserialize, Serialize};

use crate::collection::{normal, within};
use crate::project::Settings;

const HEADER: &str = "# The decisions of a Köchel collection. Köchel rewrites this file,\n\
                      # dropping all comments but this one.\n";

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default, skip_serializing_if = "is_default")]
    settings: Settings,
    /// Absolute directories by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    roots: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    park: Vec<Park>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    releases: Vec<Release>,
}

fn is_default(s: &Settings) -> bool {
    *s == Settings::default()
}

/// A release of the collection (D38), owned as a whole. Its files are those
/// of [`Track`]s, absolute in [`Decisions`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub mbid: String,
    /// For the reader of the file, as MB had them when matched.
    pub title: String,
    pub artist: String,
    pub state: ReleaseState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<Track>,
}

/// The file of an MB track; disc, position and MB recording identify it
/// when MB has changed its MBID (D38).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub disc: i32,
    pub position: i32,
    pub mb_track: String,
    pub mb_recording: String,
    pub file: String,
}

/// A parked file or directory (D51), with absolute path in [`Decisions`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Park {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The contents of `collection.yaml`, with absolute paths.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decisions {
    pub settings: Settings,
    /// Sorted by name; checked by [`check_roots`].
    pub roots: Vec<Root>,
    /// Sorted by path, each in a root.
    pub parks: Vec<Park>,
    /// In the order they were matched; each file in a root, and in one
    /// release only.
    pub releases: Vec<Release>,
}

impl Decisions {
    /// The release a file belongs to.
    pub fn release_of(&self, file: &str) -> Option<&Release> {
        self.releases.iter().find(|r| r.tracks.iter().any(|t| t.file == file))
    }
}

/// `collection.yaml` next to the collection database `db`.
pub fn path(db: &Path) -> PathBuf {
    db.with_file_name("collection.yaml")
}

/// The decisions in `file`; none if it does not exist.
pub fn load(file: &Path) -> Result<Decisions> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Decisions::default()),
        Err(e) => return Err(e).with_context(|| format!("reading {}", file.display())),
    };
    let parsed: File = serde_yaml::from_str(&text).with_context(|| format!("parsing {}", file.display()))?;
    decisions(parsed).map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))
}

fn decisions(f: File) -> std::result::Result<Decisions, String> {
    let mut roots = vec![];
    for (name, path) in f.roots {
        if !Path::new(&path).is_absolute() {
            return Err(format!("root {name}: {path} is not an absolute path"));
        }
        roots.push(Root { name, path: normal(&path) });
    }
    check_roots(&roots)?;
    let mut parks = vec![];
    for p in f.park {
        let path = absolute(&roots, &p.path).map_err(|e| format!("park {e}"))?;
        parks.push(Park { path, note: p.note });
    }
    parks.sort_by(|a, b| a.path.cmp(&b.path));
    parks.dedup_by(|a, b| a.path == b.path);
    let mut releases: Vec<Release> = vec![];
    let mut files = std::collections::HashSet::new();
    for mut r in f.releases {
        if releases.iter().any(|o| o.mbid == r.mbid) {
            return Err(format!("release {} is listed twice", r.mbid));
        }
        for t in &mut r.tracks {
            t.file = absolute(&roots, &t.file).map_err(|e| format!("release {}: file {e}", r.mbid))?;
            if !files.insert(t.file.clone()) {
                return Err(format!("release {}: the file {} is in it twice", r.mbid, t.file));
            }
        }
        releases.push(r);
    }
    Ok(Decisions { settings: f.settings, roots, parks, releases })
}

/// The absolute path of `path` as written in the file, `<root name>/<rest>`.
fn absolute(roots: &[Root], path: &str) -> std::result::Result<String, String> {
    let (name, rest) = path.split_once('/').unwrap_or((path, ""));
    let Some(root) = roots.iter().find(|r| r.name == name) else {
        return Err(format!("{path}: there is no root named {name}"));
    };
    if Path::new(rest).components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(format!("{path}: not a path in the root {name}"));
    }
    Ok(normal(&format!("{}/{rest}", root.path)))
}

/// `path` as written in the file.
fn relative(roots: &[Root], path: &str) -> Result<String> {
    let Some(root) = roots.iter().find(|r| within(path, &r.path)) else {
        bail!("{path} lies in no root");
    };
    let rest = Path::new(path).strip_prefix(&root.path)?.to_string_lossy().into_owned();
    Ok(if rest.is_empty() { root.name.clone() } else { format!("{}/{rest}", root.name) })
}

/// Write `d` to `file`, replacing it whole.
pub fn save(file: &Path, d: &Decisions) -> Result<()> {
    let mut f = File { settings: d.settings.clone(), ..File::default() };
    for r in &d.roots {
        f.roots.insert(r.name.clone(), r.path.clone());
    }
    for p in &d.parks {
        f.park.push(Park { path: relative(&d.roots, &p.path)?, note: p.note.clone() });
    }
    for r in &d.releases {
        let mut r = r.clone();
        for t in &mut r.tracks {
            t.file = relative(&d.roots, &t.file)?;
        }
        f.releases.push(r);
    }
    let empty = is_default(&f.settings) && f.roots.is_empty() && f.park.is_empty() && f.releases.is_empty();
    let text = format!("{HEADER}{}", if empty { String::new() } else { serde_yaml::to_string(&f)? });
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let tmp = file.with_extension("yaml.tmp");
    std::fs::write(&tmp, text).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, file).with_context(|| format!("writing {}", file.display()))
}

/// What is wrong with `roots`, sorted by name: an unfit or repeated name, or
/// roots that contain each other.
pub fn check_roots(roots: &[Root]) -> std::result::Result<(), String> {
    for (i, a) in roots.iter().enumerate() {
        if a.name.is_empty() || a.name.contains('/') {
            return Err(format!("{:?}: a root's name must not be empty or contain `/`", a.name));
        }
        for b in &roots[i + 1..] {
            if a.name == b.name {
                return Err(format!("two roots are named {}", a.name));
            }
            if within(&a.path, &b.path) || within(&b.path, &a.path) {
                return Err(format!("the roots {} and {} overlap: {} and {}", a.name, b.name, a.path, b.path));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_relative_to_roots_in_the_file() {
        let dir = std::env::temp_dir().join(format!("koechel-collection-file-{}", std::process::id()));
        let file = dir.join("collection.yaml");
        let track = |file: &str| Track {
            disc: 1,
            position: 1,
            mb_track: "t".into(),
            mb_recording: "r".into(),
            file: file.into(),
        };
        let d = Decisions {
            settings: Settings { languages: vec!["de".into()] },
            roots: vec![Root { name: "music".into(), path: "/m/Music".into() }],
            parks: vec![
                Park { path: "/m/Music".into(), note: None },
                Park { path: "/m/Music/Kids".into(), note: Some("never".into()) },
            ],
            releases: vec![Release {
                mbid: "m".into(),
                title: "T".into(),
                artist: "A".into(),
                state: ReleaseState::Identified,
                tracks: vec![track("/m/Music/A/1.flac")],
            }],
        };
        save(&file, &d).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("music: /m/Music"), "{text}");
        assert!(text.contains("path: music/Kids"), "{text}");
        assert!(text.contains("file: music/A/1.flac"), "{text}");
        assert_eq!(load(&file).unwrap(), d);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_park_needs_its_root() {
        let f: File = serde_yaml::from_str("roots: {a: /a}\npark: [{path: b/x}]").unwrap();
        assert!(decisions(f).unwrap_err().contains("no root named b"));
        let f: File = serde_yaml::from_str("roots: {a: /a}\npark: [{path: a/../x}]").unwrap();
        assert!(decisions(f).is_err());
    }

    #[test]
    fn a_file_is_in_one_release_only() {
        let track = "{disc: 1, position: 1, mb_track: t, mb_recording: r, file: a/1.flac}";
        let release = |m: &str| format!("{{mbid: {m}, title: T, artist: A, state: identified, tracks: [{track}]}}");
        let f: File = serde_yaml::from_str(&format!("roots: {{a: /a}}\nreleases: [{}, {}]", release("x"), release("y"))).unwrap();
        assert!(decisions(f).unwrap_err().contains("in it twice"));
    }
}
