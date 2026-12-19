//! Parking (D51): the user's marks on paths, by which files are left alone
//! until they are unparked. Part of the review layer of `collection.sqlite`.

use std::collections::HashMap;
use std::path::{Component, Path};
use std::time::SystemTime;

use anyhow::Result;
use koechel_api::{ParkChange, ParkMark, ParkRequest, Root, UnparkRequest};
use rusqlite::{Transaction, params};

use crate::collection::{Collection, unix_ns, within, write};

/// The marks, by path.
pub struct Marks(HashMap<String, bool>);

impl Marks {
    /// Whether the nearest mark on `path` or an ancestor parks it.
    pub fn parked(&self, path: &str) -> bool {
        let mut marks = Path::new(path).ancestors().filter_map(|a| self.0.get(a.to_str()?));
        marks.next().copied().unwrap_or(false)
    }
}

/// The paths as the database has them, or what is wrong with them.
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

/// Delete the marks below `path` if asked to; the number of those that remain.
fn below(tx: &Transaction, path: &str, clear: bool) -> Result<u64> {
    let paths = tx
        .prepare("SELECT path FROM park")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    let mut kept = 0;
    for p in paths.iter().filter(|p| *p != path && within(p, path)) {
        match clear {
            true => drop(tx.execute("DELETE FROM park WHERE path = ?1", [p])?),
            false => kept += 1,
        }
    }
    Ok(kept)
}

impl Collection {
    pub fn marks(&self) -> Result<Marks> {
        let mut stmt = self.conn.prepare("SELECT path, parked FROM park")?;
        Ok(Marks(stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?))
    }

    pub fn park_marks(&self) -> Result<Vec<ParkMark>> {
        let mut stmt = self.conn.prepare("SELECT path, parked, note FROM park ORDER BY path")?;
        let marks = stmt.query_map([], |r| Ok(ParkMark { path: r.get(0)?, parked: r.get(1)?, note: r.get(2)? }))?;
        Ok(marks.collect::<rusqlite::Result<_>>()?)
    }

    /// The inner error is what is wrong with the request.
    pub fn park(&mut self, r: &ParkRequest) -> Result<std::result::Result<ParkChange, String>> {
        let paths = match resolve(&self.settings()?.roots, &r.paths, true) {
            Ok(p) => p,
            Err(e) => return Ok(Err(e)),
        };
        let now = unix_ns(SystemTime::now()) / 1_000_000_000;
        let tx = write(&mut self.conn)?;
        let mut kept = 0;
        for p in &paths {
            kept += below(&tx, p, r.clear_below)?;
            tx.execute(
                "INSERT INTO park (path, parked, note, since) VALUES (?1, 1, ?2, ?3)
                 ON CONFLICT (path) DO UPDATE SET parked = 1, note = ?2, since = ?3",
                params![p, r.note, now],
            )?;
        }
        tx.commit()?;
        Ok(Ok(ParkChange { paths, marks_below: kept }))
    }

    /// The inner error is what is wrong with the request. A vanished path can
    /// still be unparked.
    pub fn unpark(&mut self, r: &UnparkRequest) -> Result<std::result::Result<ParkChange, String>> {
        let paths = match resolve(&self.settings()?.roots, &r.paths, false) {
            Ok(p) => p,
            Err(e) => return Ok(Err(e)),
        };
        let now = unix_ns(SystemTime::now()) / 1_000_000_000;
        let mut kept = 0;
        let tx = write(&mut self.conn)?;
        for p in &paths {
            kept += below(&tx, p, r.clear_below)?;
            tx.execute("DELETE FROM park WHERE path = ?1", [p])?;
            let marks = tx
                .prepare("SELECT path, parked FROM park")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            if Marks(marks).parked(p) {
                tx.execute("INSERT INTO park (path, parked, since) VALUES (?1, 0, ?2)", params![p, now])?;
            }
        }
        tx.commit()?;
        Ok(Ok(ParkChange { paths, marks_below: kept }))
    }
}
