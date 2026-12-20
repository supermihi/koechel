//! The user's decisions about the collection (D38), the source of
//! `collection.sqlite` (P4), in two files next to it: `collection.yaml`, what
//! the files are (parks, releases), and `settings.yaml`, what belongs to this
//! machine (roots, languages). Read again by every
//! [`Collection::open`](crate::collection::Collection::open), so hand edits
//! take effect at once; written whole, by a rename.
//!
//! In `collection.yaml`, a path is relative to a root: `<root name>/<rest>`.
//! In memory ([`Decisions`]) it is absolute, as in the inventory.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use koechel_api::{ReleaseState, Root};
use serde::{Deserialize, Serialize};

use crate::collection::{normal, within};
use crate::project::Settings;

const HEADER: &str = "# What the files of a Köchel collection are. Köchel rewrites this file,\n\
                      # dropping all comments but this one.\n";
const SETTINGS_HEADER: &str = "# The settings of a Köchel collection on this machine. Köchel rewrites\n\
                               # this file, dropping all comments but this one.\n";

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    park: Vec<Park>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    releases: Vec<FileRelease>,
    /// The former single file held the settings too; read, never written.
    #[serde(default, skip_serializing)]
    settings: Option<Settings>,
    #[serde(default, skip_serializing)]
    roots: Option<BTreeMap<String, String>>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsFile {
    /// [`Settings::languages`]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    languages: Vec<String>,
    /// Absolute directories by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    roots: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRelease {
    mbid: String,
    state: ReleaseState,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    files: BTreeMap<String, String>,
    /// The former format; read, never written. Names are in the database.
    #[allow(dead_code)]
    #[serde(default, skip_serializing)]
    title: Option<serde::de::IgnoredAny>,
    #[serde(default, skip_serializing)]
    #[allow(dead_code)]
    artist: Option<serde::de::IgnoredAny>,
    #[serde(default, skip_serializing)]
    tracks: Vec<OldTrack>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct OldTrack {
    disc: i32,
    position: i32,
    mb_track: String,
    mb_recording: String,
    file: String,
}

/// A release of the collection (D38), owned as a whole.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub mbid: String,
    pub state: ReleaseState,
    /// Absolute path → MBID of its MB track. A track ID that MB drops is
    /// found again by matching the files to this release.
    pub files: BTreeMap<String, String>,
}

/// A parked file or directory (D51), with absolute path in [`Decisions`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Park {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The contents of both files, with absolute paths.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decisions {
    pub settings: Settings,
    /// Sorted by name; checked by [`check_roots`].
    pub roots: Vec<Root>,
    /// Sorted by path, each in a root.
    pub parks: Vec<Park>,
    /// In the order they were identified; each file in a root, and in one
    /// release only.
    pub releases: Vec<Release>,
}

impl Decisions {
    /// The release a file belongs to.
    pub fn release_of(&self, file: &str) -> Option<&Release> {
        self.releases.iter().find(|r| r.files.contains_key(file))
    }
}

/// `collection.yaml` next to the collection database `db`.
pub fn path(db: &Path) -> PathBuf {
    db.with_file_name("collection.yaml")
}

/// `settings.yaml` next to `collection.yaml`.
fn settings_path(file: &Path) -> PathBuf {
    file.with_file_name("settings.yaml")
}

/// The text of `file`; `None` if it does not exist.
fn read(file: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(file) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", file.display())),
    }
}

/// The decisions in `file`, `collection.yaml`, and `settings.yaml` next to
/// it; none of a file that does not exist.
pub fn load(file: &Path) -> Result<Decisions> {
    let s = settings_path(file);
    let settings: Option<SettingsFile> = match read(&s)? {
        Some(t) => Some(serde_yaml::from_str(&t).with_context(|| format!("parsing {}", s.display()))?),
        None => None,
    };
    let parsed: File = match read(file)? {
        Some(t) => serde_yaml::from_str(&t).with_context(|| format!("parsing {}", file.display()))?,
        None => File::default(),
    };
    decisions(parsed, settings).map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))
}

fn decisions(f: File, s: Option<SettingsFile>) -> std::result::Result<Decisions, String> {
    let s = s.unwrap_or_else(|| SettingsFile {
        languages: f.settings.unwrap_or_default().languages,
        roots: f.roots.unwrap_or_default(),
    });
    let mut roots = vec![];
    for (name, path) in s.roots {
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
    let mut seen = std::collections::HashSet::new();
    for r in f.releases {
        if releases.iter().any(|o| o.mbid == r.mbid) {
            return Err(format!("release {} is listed twice", r.mbid));
        }
        let old = r.tracks.into_iter().map(|t| (t.file, t.mb_track));
        let mut files = BTreeMap::new();
        for (file, track) in r.files.into_iter().chain(old) {
            let file = absolute(&roots, &file).map_err(|e| format!("release {}: file {e}", r.mbid))?;
            if !seen.insert(file.clone()) {
                return Err(format!("release {}: the file {file} is in the collection twice", r.mbid));
            }
            files.insert(file, track);
        }
        releases.push(Release { mbid: r.mbid, state: r.state, files });
    }
    Ok(Decisions { settings: Settings { languages: s.languages }, roots, parks, releases })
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

/// Write `d` to `file`, `collection.yaml`, and `settings.yaml` next to it,
/// replacing them whole.
pub fn save(file: &Path, d: &Decisions) -> Result<()> {
    let mut s = SettingsFile { languages: d.settings.languages.clone(), ..SettingsFile::default() };
    for r in &d.roots {
        s.roots.insert(r.name.clone(), r.path.clone());
    }
    let mut f = File::default();
    for p in &d.parks {
        f.park.push(Park { path: relative(&d.roots, &p.path)?, note: p.note.clone() });
    }
    for r in &d.releases {
        let files = r.files.iter().map(|(p, t)| Ok((relative(&d.roots, p)?, t.clone()))).collect::<Result<_>>()?;
        f.releases.push(FileRelease { mbid: r.mbid.clone(), state: r.state, files, title: None, artist: None, tracks: vec![] });
    }
    let settings_empty = s.languages.is_empty() && s.roots.is_empty();
    let empty = f.park.is_empty() && f.releases.is_empty();
    let yaml = |empty: bool, text: Result<String, serde_yaml::Error>| -> Result<String> {
        Ok(if empty { String::new() } else { text? })
    };
    // Settings first: the old single file would otherwise lose them.
    write_whole(&settings_path(file), &format!("{SETTINGS_HEADER}{}", yaml(settings_empty, serde_yaml::to_string(&s))?))?;
    write_whole(file, &format!("{HEADER}{}", yaml(empty, serde_yaml::to_string(&f))?))
}

fn write_whole(file: &Path, text: &str) -> Result<()> {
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

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("koechel-collection-file-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("collection.yaml")
    }

    #[test]
    fn paths_are_relative_to_roots_in_the_file() {
        let file = temp("paths");
        let d = Decisions {
            settings: Settings { languages: vec!["de".into()] },
            roots: vec![Root { name: "music".into(), path: "/m/Music".into() }],
            parks: vec![
                Park { path: "/m/Music".into(), note: None },
                Park { path: "/m/Music/Kids".into(), note: Some("never".into()) },
            ],
            releases: vec![Release {
                mbid: "m".into(),
                state: ReleaseState::Identified,
                files: BTreeMap::from([("/m/Music/A/1.flac".into(), "t".into())]),
            }],
        };
        save(&file, &d).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("path: music/Kids"), "{text}");
        assert!(text.contains("music/A/1.flac: t"), "{text}");
        let settings = std::fs::read_to_string(settings_path(&file)).unwrap();
        assert!(settings.contains("music: /m/Music") && settings.contains("- de"), "{settings}");
        assert_eq!(load(&file).unwrap(), d);
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn the_former_single_file_is_read() {
        let old = "settings: {languages: [de]}\nroots: {a: /a}\nreleases:\n- {mbid: m, title: T, artist: A, state: added, \
                   tracks: [{disc: 1, position: 1, mb_track: t, mb_recording: r, file: a/1.flac}]}\n";
        let d = decisions(serde_yaml::from_str(old).unwrap(), None).unwrap();
        assert_eq!(d.settings.languages, ["de"]);
        assert_eq!(d.roots, [Root { name: "a".into(), path: "/a".into() }]);
        assert_eq!(d.releases[0].files, BTreeMap::from([("/a/1.flac".into(), "t".into())]));
        let file = temp("former");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, old).unwrap();
        save(&file, &load(&file).unwrap()).unwrap();
        assert_eq!(load(&file).unwrap(), d);
        assert!(!std::fs::read_to_string(&file).unwrap().contains("title"));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    fn with_roots(yaml: &str) -> std::result::Result<Decisions, String> {
        let s: SettingsFile = serde_yaml::from_str("roots: {a: /a}").unwrap();
        decisions(serde_yaml::from_str(yaml).unwrap(), Some(s))
    }

    #[test]
    fn a_park_needs_its_root() {
        assert!(with_roots("park: [{path: b/x}]").unwrap_err().contains("no root named b"));
        assert!(with_roots("park: [{path: a/../x}]").is_err());
    }

    #[test]
    fn a_file_is_in_one_release_only() {
        let yaml = "releases: [{mbid: x, state: identified, files: {a/1.flac: t}}, {mbid: y, state: identified, files: {a/1.flac: u}}]";
        assert!(with_roots(yaml).unwrap_err().contains("twice"));
    }
}
