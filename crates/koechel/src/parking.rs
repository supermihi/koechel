//! Parking (D51): the user's marks on paths, by which files are left alone
//! until they are unparked. Kept in `collection.yaml`.

use std::collections::HashSet;
use std::path::{Component, Path};

use anyhow::Result;
use koechel_api::{ParkChange, ParkMark, ParkRequest, Root, UnparkRequest};

use crate::collection::{Collection, within};
use crate::collection_file::{Decisions, Park};

/// The parked paths.
pub struct Marks(HashSet<String>);

impl Marks {
    /// Whether `path` or an ancestor is parked.
    pub fn parked(&self, path: &str) -> bool {
        Path::new(path).ancestors().any(|a| a.to_str().is_some_and(|a| self.0.contains(a)))
    }
}

/// The paths as the inventory has them, or what is wrong with them.
/// `existing`: they must exist.
fn resolve(roots: &[Root], paths: &[String], existing: bool) -> std::result::Result<Vec<String>, String> {
    let one = |p: &String| {
        let path = Path::new(p);
        if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
            return Err(format!("{p}: not an absolute path without `..`"));
        }
        let path = match path.canonicalize() {
            Ok(c) => c,
            Err(e) if existing => return Err(format!("{p}: {e}")),
            Err(_) => path.components().collect(),
        };
        let path = path.into_os_string().into_string().map_err(|_| format!("{p}: not UTF-8"))?;
        match roots.iter().any(|r| within(&path, &r.path)) {
            true => Ok(path),
            false => Err(format!("{p} does not lie in a root")),
        }
    };
    paths.iter().map(one).collect()
}

/// Remove the parks below `path` if asked to; the number of those that remain.
fn below(d: &mut Decisions, path: &str, clear: bool) -> u64 {
    let is_below = |p: &Park| p.path != path && within(&p.path, path);
    let n = d.parks.iter().filter(|p| is_below(p)).count() as u64;
    match clear {
        true => {
            d.parks.retain(|p| !is_below(p));
            0
        }
        false => n,
    }
}

impl Collection {
    pub fn marks(&self) -> Result<Marks> {
        Ok(Marks(self.decisions.parks.iter().map(|p| p.path.clone()).collect()))
    }

    pub fn park_marks(&self) -> Result<Vec<ParkMark>> {
        Ok(self.decisions.parks.iter().map(|p| ParkMark { path: p.path.clone(), note: p.note.clone() }).collect())
    }

    /// The inner error is what is wrong with the request.
    pub fn park(&mut self, r: &ParkRequest) -> Result<std::result::Result<ParkChange, String>> {
        let paths = match resolve(&self.decisions.roots, &r.paths, true) {
            Ok(p) => p,
            Err(e) => return Ok(Err(e)),
        };
        self.decide(|d| {
            let mut kept = 0;
            for p in &paths {
                kept += below(d, p, r.clear_below);
                d.parks.retain(|m| m.path != *p);
                d.parks.push(Park { path: p.clone(), note: r.note.clone() });
            }
            d.parks.sort_by(|a, b| a.path.cmp(&b.path));
            Ok(ParkChange { paths: paths.clone(), marks_below: kept })
        })
    }

    /// The inner error is what is wrong with the request, e.g. a path in a
    /// parked directory. A vanished path can still be unparked.
    pub fn unpark(&mut self, r: &UnparkRequest) -> Result<std::result::Result<ParkChange, String>> {
        let paths = match resolve(&self.decisions.roots, &r.paths, false) {
            Ok(p) => p,
            Err(e) => return Ok(Err(e)),
        };
        self.decide(|d| {
            let mut kept = 0;
            for p in &paths {
                kept += below(d, p, r.clear_below);
                d.parks.retain(|m| m.path != *p);
            }
            for p in &paths {
                if let Some(m) = d.parks.iter().find(|m| within(p, &m.path)) {
                    return Err(format!("{p} lies in the parked {}; unpark that", m.path));
                }
            }
            Ok(ParkChange { paths: paths.clone(), marks_below: kept })
        })
    }
}
