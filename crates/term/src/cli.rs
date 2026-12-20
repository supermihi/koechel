//! `kv`: stateless batch CLI over the HTTP API (D27). Every call carries the
//! full selection state (`--pill`, `--text`, `--group`), so multi-step
//! walkthroughs are a sequence of self-contained calls. `kv repl` and
//! `kv tui` are the session-stateful alternatives for walking through by hand.
//!
//! These are the commands of `kv` that are API clients; the `kv` binary adds
//! those that serve, and connects these to a server.

use std::io::IsTerminal;
use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Subcommand};
use serde::Serialize;

use koechel_api::client::Client;
use crate::display::{around_title, by, names, title};
use crate::outline::{self, Header, Item, Known, Line, divider, year};
use koechel_api::{
    CandidateDetail, CandidateList, CollectionRelease, CoverageCounts, ReleaseState, Evidence, GroupKey, InventorySettingsChange, ParkChange, ParkMark, UpdatePhase, PendingSync, ProjectStatus, SyncStatus,
    ParkRequest, Pill, Query, RecordingRow, Root, ScanRequest, Strength, UnparkRequest,
};

/// The options of every `kv` command.
#[derive(Args)]
pub struct Global {
    /// The directory with the user's data: `collection.yaml` and
    /// `settings.yaml`, the user's decisions, and the databases `kv.sqlite`, served in-process unless
    /// --server is given, and `collection.sqlite`; default: `koechel` in the
    /// user's data directory.
    #[arg(long, env = "KOECHEL_HOME", global = true)]
    pub home: Option<PathBuf>,
    /// Base URL of a running `kv serve` to use instead of --home,
    /// e.g. http://127.0.0.1:7878.
    #[arg(long, global = true)]
    pub server: Option<String>,
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    pub json: bool,
}

#[derive(Subcommand)]
pub enum Command {
    /// Suggestion list completing the trailing words of the typed text,
    /// consistent with the current pills and the other words.
    Suggest {
        #[command(flatten)]
        query: QueryArgs,
        /// The search field's text (instead of --text).
        #[arg(conflicts_with = "text")]
        typed: Option<String>,
    },
    /// Result list for the current pills and free text.
    Results {
        #[command(flatten)]
        query: QueryArgs,
    },
    /// A recording by id: its tracks and the albums it is owned on.
    Recording { id: String },
    /// An album by id: its recordings.
    Album { id: String },
    /// An artist by MBID: its display name.
    Artist { id: String },
    /// A work by MBID: its display name.
    Work { id: String },
    /// Interactive session: pick suggestions and expand rows by number.
    Repl {
        /// Initial selection state.
        #[command(flatten)]
        query: QueryArgs,
    },
    /// Keyboard-driven terminal UI.
    Tui {
        #[command(flatten)]
        start: TuiArgs,
    },
    /// The inventory of your audio files.
    Inventory {
        #[command(subcommand)]
        command: InventoryCommand,
    },
    /// The releases your audio files could belong to.
    Match {
        #[command(subcommand)]
        command: MatchCommand,
    },
    /// The releases of your collection.
    Release {
        #[command(subcommand)]
        command: ReleaseCommand,
    },
    /// Update the files: scan the directories, then match them; wait for the end.
    Update {
        /// Read all files, not only new and changed ones.
        #[arg(long)]
        full: bool,
    },
    /// Rebuild the music database from the added releases and MusicBrainz;
    /// a sync if MusicBrainz has changed since it was built.
    Project,
    /// Sync the music database with MusicBrainz and wait for the end: if the
    /// collection is unchanged, the new one is in use at once, else once accepted.
    Sync {
        /// Only tell whether MusicBrainz has changed, and what is pending.
        #[arg(long, conflicts_with = "accept")]
        status: bool,
        /// Put the pending sync in use.
        #[arg(long)]
        accept: bool,
    },
}

#[derive(Subcommand)]
pub enum ReleaseCommand {
    /// The releases of the collection.
    List,
    /// Add releases, by MBID, to the music database, and wait until they are in.
    Add {
        #[arg(required = true)]
        ids: Vec<String>,
    },
}

#[derive(Subcommand)]
pub enum InventoryCommand {
    /// Show the directories to scan or, given any, replace them.
    Roots {
        /// `[NAME=]PATH`; the name defaults to the directory's. A known name
        /// with another path moves that root.
        roots: Vec<String>,
        /// Remove roots even if parks lie in them, dropping those.
        #[arg(long)]
        force: bool,
    },
    /// Scan the directories and wait for the end.
    Scan {
        /// Read all files, not only new and changed ones.
        #[arg(long)]
        full: bool,
        /// List the files that could not be read.
        #[arg(long)]
        errors: bool,
    },
    /// How many files are identified, per subdirectory.
    Coverage { path: Option<PathBuf> },
    /// Leave files or directories alone until they are unparked.
    Park {
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// Why.
        #[arg(long)]
        note: Option<String>,
        /// Also unpark what was parked below the paths.
        #[arg(long)]
        all: bool,
    },
    /// Unpark files or directories; not inside a parked directory.
    Unpark {
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// Also unpark what was parked below the paths.
        #[arg(long)]
        all: bool,
    },
    /// What is parked.
    Parked,
}

#[derive(Subcommand)]
pub enum MatchCommand {
    /// Match the files of the inventory, and wait for the end.
    Run,
    /// The candidates found, best evidence first.
    List {
        /// Only those with a file in this directory.
        path: Option<PathBuf>,
        /// Only these strengths of evidence, e.g. `--strength unique`.
        #[arg(long = "strength", value_delimiter = ',', value_parser = parse_strength)]
        strengths: Vec<Strength>,
        /// At most this many.
        #[arg(long)]
        limit: Option<usize>,
    },
    /// A candidate: the releases that fit, and its files.
    Show {
        id: i64,
        /// List the tracks of all editions, not only those of the first.
        #[arg(long)]
        all: bool,
    },
    /// Identify a candidate's files as one of its releases.
    Identify {
        id: i64,
        /// Release MBID; needed if the candidate has several editions.
        #[arg(long)]
        release: Option<String>,
    },
}

fn parse_strength(s: &str) -> Result<Strength, String> {
    Strength::parse(s).ok_or_else(|| "unique or ambiguous".into())
}

#[derive(Args)]
pub struct QueryArgs {
    /// Pill as `artist:<mbid>`, `work:<mbid>` or `album:<mbid>`; repeatable.
    #[arg(long = "pill")]
    pills: Vec<Pill>,
    /// The search field's text: words not turned into pills.
    #[arg(long = "text", id = "text")]
    text: Option<String>,
    /// Keys to group results by, outermost first, e.g. `composer,work`.
    #[arg(long = "group", value_delimiter = ',')]
    grouping: Vec<GroupKey>,
}

/// What `kv tui` starts with: no text, which the search field starts without.
#[derive(Args)]
pub struct TuiArgs {
    /// Initial pill as `artist:<mbid>`, `work:<mbid>` or `album:<mbid>`; repeatable.
    #[arg(long = "pill")]
    pills: Vec<Pill>,
    /// Initial grouping, outermost first, e.g. `composer,work`.
    #[arg(long = "group", value_delimiter = ',')]
    grouping: Vec<GroupKey>,
}

impl From<TuiArgs> for Query {
    fn from(a: TuiArgs) -> Self {
        Query { pills: a.pills, grouping: a.grouping, ..Query::default() }
    }
}

impl From<QueryArgs> for Query {
    fn from(a: QueryArgs) -> Self {
        Query { pills: a.pills, text: a.text, grouping: a.grouping, ..Query::default() }
    }
}

/// Run `command` against the server `connect` gives, printing JSON if `json`.
pub fn run(command: Command, json: bool, connect: impl FnOnce() -> Result<Client>) -> Result<()> {
    match command {
        Command::Suggest { query, typed } => {
            let mut query: Query = query.into();
            if typed.is_some() {
                query.text = typed;
            }
            let s = connect()?.suggest(&query)?;
            emit(json, &s, |s| {
                s.iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let by = by(&s.entity, &[]);
                        let by = if by.is_empty() { by } else { format!(" ({by})") };
                        let rest = if s.remaining_text.is_empty() { String::new() } else { format!(" + \"{}\"", s.remaining_text) };
                        format!("{:>3}. {}{by} — {}{rest}", i + 1, s.entity.name(), s.entity.pill().kind().as_str())
                    })
                    .collect()
            })
        }
        Command::Results { query } => {
            let query: Query = query.into();
            let results = connect()?.results(&query)?;
            emit(json, &results, |results| {
                let mut n = 0;
                let lines = outline::outline(results, &query.grouping, &query.pills, |_| true);
                let out: Vec<String> = lines
                    .iter()
                    .map(|l| {
                        let indent = "  ".repeat(l.depth);
                        match &l.item {
                            Item::Divider(key) => format!("     {indent}── {}", divider(*key, &query.pills)),
                            _ => {
                                n += 1;
                                format!("{n:>3}. {indent}{}", outline_line(l))
                            }
                        }
                    })
                    .collect();
                out
            })
        }
        Command::Recording { id } => {
            let p = connect()?.recording(&id)?;
            emit(json, &p, |p| {
                let side = p.summary.side_performers();
                let side = (!side.is_empty()).then(|| format!("  with: {}", names(&side, ", ")));
                let recs = p.tracks.iter().map(|r| format!("  {}", r.title));
                let owned = p.summary.owned_on.iter().map(|a| format!("  owned on: {}", a.title));
                side.into_iter().chain(recs).chain(owned).collect()
            })
        }
        Command::Album { id } => {
            let a = connect()?.album(&id)?;
            emit(json, &a, |a| {
                a.recordings.iter().map(|p| format!("  {}", row_line(p))).collect()
            })
        }
        Command::Artist { id } => emit(json, &connect()?.artist(&id)?, |a| {
            let roles = a.roles.iter().map(|r| format!("{} {}", r.role.as_str(), r.recordings)).collect::<Vec<_>>();
            vec![a.name.clone(), format!("  {:?}, {} albums; {}", a.kind, a.albums, roles.join(", "))]
        }),
        Command::Work { id } => emit(json, &connect()?.work(&id)?, |w| {
            let composers = w.composers.iter().map(|c| c.name.as_str()).collect::<Vec<_>>();
            let mut lines = vec![w.name.clone(), format!("  {}; {} recordings", composers.join(", "), w.recordings)];
            lines.extend(w.parts.iter().map(|p| format!("  - {}", p.title)));
            lines
        }),
        Command::Repl { query } => crate::repl::run(connect()?, query.into()),
        Command::Tui { start } => crate::tui::run(connect()?, start.into()),
        Command::Inventory { command } => inventory(&connect()?, command, json),
        Command::Match { command } => matching(&connect()?, command, json),
        Command::Release { command } => release(&connect()?, command, json),
        Command::Update { full } => {
            let client = connect()?;
            let mut status = client.start_update(&ScanRequest { full })?;
            while status.running {
                std::thread::sleep(std::time::Duration::from_millis(300));
                status = client.update_status()?;
                if !json && std::io::stderr().is_terminal() {
                    match status.phase {
                        Some(UpdatePhase::Scanning) => eprint!("\rscanning: {} of {} files", status.scan.done, status.scan.files),
                        Some(UpdatePhase::Matching) => eprint!("\rmatching…                    "),
                        None => {}
                    }
                }
            }
            if !json && std::io::stderr().is_terminal() {
                eprintln!();
            }
            let failure = status.scan.failure.clone().or_else(|| status.matching.as_ref().and_then(|m| m.failure.clone()));
            emit(json, &status, |s| {
                let sc = &s.scan;
                let mut lines = vec![format!(
                    "{} files: {} added, {} changed, {} unchanged; {} removed; {} not readable",
                    sc.files, sc.added, sc.changed, sc.unchanged, sc.removed, sc.errors.len()
                )];
                match &s.matching {
                    Some(m) => lines.push(format!("{} candidates, with {} of {} files", m.candidates, m.matched_files, m.files)),
                    None => lines.push("not matched: the server has no MusicBrainz database".into()),
                }
                lines
            })?;
            match failure {
                Some(f) => anyhow::bail!("{f}"),
                None => Ok(()),
            }
        }
        Command::Project => emit(json, &connect()?.project()?, |o| {
            let mut lines = vec![projected_line(&o.projected)];
            if let Some(p) = &o.pending {
                lines.push("not in use: MusicBrainz has changed, and it changes the collection".into());
                lines.extend(pending_lines(p));
            }
            lines
        }),
        Command::Sync { status, accept } => {
            let client = connect()?;
            let s = if status {
                client.sync_status()?
            } else if accept {
                client.accept_sync()?
            } else {
                let mut s = client.sync()?;
                while s.running {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    s = client.sync_status()?;
                }
                s
            };
            emit(json, &s, sync_lines)?;
            match (&s.failure, status) {
                (Some(f), false) => anyhow::bail!("{f}"),
                _ => Ok(()),
            }
        }
    }
}

/// Paths on the command line are relative to the working directory, those of
/// the API absolute. (A remote server would need absolute ones anyway.)
fn absolute(p: PathBuf) -> Result<String> {
    let p = p.canonicalize().or_else(|_| std::path::absolute(&p))?;
    p.into_os_string().into_string().map_err(|p| anyhow::anyhow!("{}: not UTF-8", p.display()))
}

fn all(paths: Vec<PathBuf>) -> Result<Vec<String>> {
    paths.into_iter().map(absolute).collect()
}

/// A root from `[NAME=]PATH`. `~` is left to the server.
fn root(arg: &str) -> Result<Root> {
    let (name, path) = match arg.split_once('=') {
        Some((name, path)) if !name.contains('/') => (Some(name.to_string()), path),
        _ => (None, arg),
    };
    let path = match path.starts_with('~') {
        true => path.to_string(),
        false => absolute(PathBuf::from(path))?,
    };
    let name = name.unwrap_or_else(|| path.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_string());
    Ok(Root { name, path })
}

fn park_lines(done: &str, c: &ParkChange) -> Vec<String> {
    let mut lines: Vec<String> = c.paths.iter().map(|p| format!("{done} {p}")).collect();
    if c.marks_below > 0 {
        lines.push(format!("{} parks below still apply (see `parked`, or repeat with --all)", c.marks_below));
    }
    lines
}

fn inventory(client: &Client, command: InventoryCommand, json: bool) -> Result<()> {
    match command {
        InventoryCommand::Roots { roots, force } => {
            let settings = match roots.is_empty() {
                true => client.inventory_settings()?,
                false => {
                    let roots = roots.iter().map(|r| root(r)).collect::<Result<_>>()?;
                    client.set_inventory_settings(&InventorySettingsChange { roots, force })?
                }
            };
            emit(json, &settings, |s| s.roots.iter().map(|r| format!("{}={}", r.name, r.path)).collect())
        }
        InventoryCommand::Park { paths, note, all: clear_below } => {
            let change = client.park(&ParkRequest { paths: all(paths)?, note, clear_below })?;
            emit(json, &change, |c| park_lines("parked", c))
        }
        InventoryCommand::Unpark { paths, all: clear_below } => {
            let change = client.unpark(&UnparkRequest { paths: all(paths)?, clear_below })?;
            emit(json, &change, |c| park_lines("unparked", c))
        }
        InventoryCommand::Parked => emit(json, &client.parked()?, |marks| {
            let line = |m: &ParkMark| {
                let note = m.note.as_ref().map_or(String::new(), |n| format!(" ({n})"));
                format!("{}{note}", m.path)
            };
            marks.iter().map(line).collect()
        }),
        InventoryCommand::Scan { full, errors } => {
            let mut status = client.start_scan(&ScanRequest { full })?;
            while status.running {
                std::thread::sleep(std::time::Duration::from_millis(300));
                status = client.scan_status()?;
                if !json && std::io::stderr().is_terminal() {
                    eprint!("\r{} of {} files", status.done, status.files);
                }
            }
            if !json && std::io::stderr().is_terminal() {
                eprintln!();
            }
            emit(json, &status, |s| {
                let summary = format!(
                    "{} files: {} added, {} changed, {} unchanged; {} removed; {} not readable",
                    s.files, s.added, s.changed, s.unchanged, s.removed, s.errors.len()
                );
                let list = s.errors.iter().filter(|_| errors).map(|e| format!("  {}: {}", e.path, e.message));
                std::iter::once(summary).chain(list).collect()
            })?;
            match status.failure {
                Some(f) => anyhow::bail!("{f}"),
                None => Ok(()),
            }
        }
        InventoryCommand::Coverage { path } => {
            let path = path.map(absolute).transpose()?;
            emit(json, &client.coverage(path.as_deref())?, |c| {
                let line = |counts: &CoverageCounts, name: &str| {
                    let c = counts;
                    format!(
                        "{:>7} {:>7} {:>8} {:>8} {:>12} {:>7} {:>6} {:>11} {:>9}  {name}",
                        c.files, c.parked, c.release_id, c.mb_track_id, c.mb_recording_id, c.disc_id, c.unidentified, c.unreadable, c.resolved
                    )
                };
                let header = format!(
                    "{:>7} {:>7} {:>8} {:>8} {:>12} {:>7} {:>6} {:>11} {:>9}",
                    "files", "parked", "release", "mb track", "mb recording", "disc", "none", "unreadable", "resolved"
                );
                let children = c.children.iter().map(|d| line(&d.counts, &d.path));
                let total = line(&c.total, c.path.as_deref().unwrap_or("total"));
                std::iter::once(header).chain(children).chain([total]).collect()
            })
        }
    }
}

fn matching(client: &Client, command: MatchCommand, json: bool) -> Result<()> {
    match command {
        MatchCommand::Run => {
            let mut status = client.start_match()?;
            while status.running {
                std::thread::sleep(std::time::Duration::from_millis(300));
                status = client.match_status()?;
            }
            if let Some(f) = status.failure {
                anyhow::bail!("{f}");
            }
            emit(json, &status, |s| {
                vec![format!(
                    "{} candidates, with {} of {} files; {} IDs are unknown to MusicBrainz",
                    s.candidates, s.matched_files, s.files, s.unknown_ids
                )]
            })
        }
        MatchCommand::List { path, strengths, limit } => {
            let path = path.map(absolute).transpose()?;
            emit(json, &client.candidates_page(&strengths, path.as_deref(), limit, 0)?, candidate_lines)
        }
        MatchCommand::Show { id, all } => emit(json, &client.candidate(id)?, |c| candidate_detail_lines(c, all)),
        MatchCommand::Identify { id, release } => {
            let release = match release {
                Some(r) => r,
                None => {
                    let c = client.candidate(id)?;
                    match c.editions.as_slice() {
                        [e] => e.release_id.clone(),
                        _ => anyhow::bail!("candidate {id} has {} editions: choose one with --release", c.editions.len()),
                    }
                }
            };
            emit(json, &client.identify(id, &release)?, |r| vec![release_line(r)])
        }
    }
}

fn release_line(r: &CollectionRelease) -> String {
    let state = match r.state {
        ReleaseState::Identified => "identified",
        ReleaseState::Added if r.searchable => "added",
        ReleaseState::Added => "adding",
    };
    let name = match (&r.title, &r.artist) {
        (Some(t), Some(a)) => format!("{t} — {a}"),
        _ => "(name unknown until the next match)".into(),
    };
    format!("{state:<10}  {name} ({} files)  {}", r.files, r.release_id)
}

fn projected_line(p: &ProjectStatus) -> String {
    format!("{} releases: {} albums, {} recordings", p.releases, p.albums, p.recordings)
}

fn sequence(s: Option<i32>) -> String {
    s.map_or("?".into(), |s| s.to_string())
}

fn pending_lines(p: &PendingSync) -> Vec<String> {
    let mut lines = vec![format!("pending sync, replication {} → {}: {}", sequence(p.from), sequence(p.to), projected_line(&p.projected))];
    lines.extend(p.changes.iter().map(|c| format!("  {}: {} added, {} removed, {} changed", c.table, c.added, c.removed, c.changed)));
    lines.push("accept it with `kv sync --accept`".into());
    lines
}

fn sync_lines(s: &SyncStatus) -> Vec<String> {
    let mut lines = vec![match (s.behind, s.mirror) {
        (true, _) => format!(
            "MusicBrainz has changed since the music database was built (replication {} → {}): adding waits for a sync",
            sequence(s.home),
            sequence(s.mirror)
        ),
        (false, None) => "no MusicBrainz replication to sync with".into(),
        (false, Some(m)) => format!("in sync with MusicBrainz (replication {m})"),
    }];
    lines.extend(s.failure.iter().map(|f| format!("the last sync failed: {f}")));
    lines.extend(s.pending.iter().flat_map(pending_lines));
    lines
}

fn release(client: &Client, command: ReleaseCommand, json: bool) -> Result<()> {
    match command {
        ReleaseCommand::List => emit(json, &client.releases()?, |all| all.iter().map(release_line).collect()),
        ReleaseCommand::Add { ids } => {
            client.add(&ids)?;
            let mut status = client.add_status()?;
            while status.running {
                std::thread::sleep(std::time::Duration::from_millis(300));
                status = client.add_status()?;
            }
            if let Some(f) = &status.failure {
                anyhow::bail!("{f}");
            }
            let added: Vec<CollectionRelease> = client.releases()?.into_iter().filter(|r| ids.contains(&r.release_id)).collect();
            emit(json, &added, |all| all.iter().map(release_line).collect())
        }
    }
}

fn candidate_lines(list: &CandidateList) -> Vec<String> {
    let mut lines: Vec<String> = list
        .candidates
        .iter()
        .map(|c| {
            let mut notes = vec![format!("{} files", c.files)];
            notes.extend((c.directories > 1).then(|| format!("{} directories", c.directories)));
            notes.extend((c.editions > 1).then(|| format!("{} editions", c.editions)));
            notes.extend((c.albums > 1).then(|| format!("{} albums", c.albums)));
            notes.extend((c.conflicts > 0).then(|| format!("{} conflicts", c.conflicts)));
            format!("{:<9} {:>5}  {} — {} ({})", c.strength.name(), c.id, c.title, c.artist, notes.join(", "))
        })
        .collect();
    if (list.candidates.len() as u64) < list.total {
        lines.push(format!("({} of {})", list.candidates.len(), list.total));
    }
    if list.hidden > 0 {
        lines.push(format!("({} hidden: files parked or gone)", list.hidden));
    }
    if list.outdated {
        lines.push("(outdated: repeat `match run`)".into());
    }
    lines
}

fn candidate_detail_lines(c: &CandidateDetail, all: bool) -> Vec<String> {
    let time = |ms: Option<i64>| ms.map_or("?".into(), |ms| format!("{}:{:02}", ms / 60000, ms / 1000 % 60));
    let mut lines = vec![];
    for (i, e) in c.editions.iter().enumerate() {
        let about = [&e.date, &e.country, &e.format, &e.catalog_number].into_iter().flatten().cloned();
        lines.push(format!("{}. {} — {} [{}]", i + 1, e.title, e.artist, about.collect::<Vec<_>>().join(", ")));
        lines.push(format!("   by {}", e.grounds.iter().map(|g| g.name()).collect::<Vec<_>>().join(", ")));
        lines.push(format!("   https://musicbrainz.org/release/{}", e.release_id));
        if i > 0 && !all {
            continue;
        }
        for t in &e.mb_tracks {
            let evidence = match t.evidence {
                Evidence::MbTrack => "MB track ID",
                Evidence::MbRecording => "MB recording ID",
                Evidence::Duration => "duration",
            };
            let conflict = if t.conflict { ", other MB recording ID" } else { "" };
            let times = format!("{}, file {}", time(t.length_ms), time(t.file_duration_ms));
            lines.push(format!("   {}-{} {} ({times}; {evidence}{conflict})", t.disc, t.position, t.title));
            lines.push(format!("       {}", t.file));
        }
    }
    lines
}

fn emit<T: Serialize>(json: bool, value: &T, text: impl Fn(&T) -> Vec<String>) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(value)?);
    } else {
        let lines = text(value);
        if lines.is_empty() {
            println!("(nothing)");
        }
        for l in lines {
            println!("{l}");
        }
    }
    Ok(())
}

fn outline_line(l: &Line) -> String {
    match &l.item {
        Item::Divider(_) => String::new(),
        Item::Result(r) => {
            let via = l.via().map_or(String::new(), |v| format!(" — {v}"));
            let heading = l.heading.as_ref().map_or(String::new(), |h| format!("{} ⇒ ", header_line(h)));
            format!("{heading}{}{via}", row_line(&r.row))
        }
        Item::Group(h) => header_line(h),
    }
}

fn header_line(h: &Header) -> String {
    let steps = h.shown(&Known::default()).into_iter().map(|s| {
        let (before, after) = around_title(&s.composers, s.composer_first);
        let name = format!("{before}{}{after}", s.name);
        let parts = [name, s.by, s.year.map(|y| y.to_string()).unwrap_or_default()];
        parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" — ")
    });
    let mut parts = vec![steps.collect::<Vec<_>>().join(" › "), h.note()];
    parts.retain(|p| !p.is_empty());
    let pills = h.entities().map(|e| e.pill().to_string()).collect::<Vec<_>>().join(" ");
    format!("{}  [{pills}]", parts.join(" — "))
}

fn row_line(p: &RecordingRow) -> String {
    format!(
        "{} — {}{} — {} — owned on {} album(s)  [{}]",
        title(p),
        names(&p.performers(), " / "),
        match p.side_performers().len() {
            0 => String::new(),
            n => format!(" +{n}"),
        },
        year(p.year),
        p.owned_on.len(),
        p.id
    )
}
