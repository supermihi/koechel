//! `kv-tui`: the keyboard-driven terminal UI (decision D24). All data
//! comes from the HTTP API (D23) through [`koechel_api::client::Client`],
//! which the caller of [`run`] provides: this library knows no server.

pub mod app;
pub mod ui;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;
use clap::Parser;
use koechel_api::client::Client;
use koechel_api::{GroupKey, Pill, Query};
use ratatui::crossterm::event::{self, Event};

pub use app::App;

/// Köchel terminal UI.
#[derive(Parser)]
#[command(name = "kv-tui")]
struct Cli {
    /// Base URL of a running `kv serve` to use instead of --db,
    /// e.g. http://127.0.0.1:7878.
    #[arg(long)]
    server: Option<String>,
    /// Database to serve in-process when no --server is given.
    #[arg(long, env = "KV_DB")]
    db: Option<PathBuf>,
    /// Initial pill as `artist:<mbid>`, `work:<mbid>` or `album:<mbid>`; repeatable.
    #[arg(long = "pill")]
    pills: Vec<Pill>,
    /// Initial grouping, outermost first, e.g. `composer,work`.
    #[arg(long = "group", value_delimiter = ',')]
    grouping: Vec<GroupKey>,
    /// Leave out indirect results.
    #[arg(long)]
    hide_indirect: bool,
}

/// Parse the command line, connect, run the UI until the user quits.
/// `connect` turns `--server` and `--db` into a client.
pub fn run(
    args: impl IntoIterator<Item = impl Into<OsString> + Clone>,
    connect: impl FnOnce(Option<String>, Option<&Path>) -> Result<Client>,
) -> Result<()> {
    let cli = Cli::parse_from(args);
    let client = connect(cli.server, cli.db.as_deref())?;
    let query = Query { pills: cli.pills, grouping: cli.grouping, hide_indirect: cli.hide_indirect, ..Query::default() };
    // Fail before taking over the terminal if the server is unreachable.
    client.results(&query)?;
    let mut app = App::with_query(client, query)?;
    ratatui::run(|terminal| -> Result<()> {
        while !app.quit {
            terminal.draw(|f| ui::draw(&app, f))?;
            // Wait for a key, or until the suggestion list is due.
            let timeout = app.suggest_at.map_or(Duration::from_secs(60), |t| t.saturating_duration_since(Instant::now()));
            if event::poll(timeout)?
                && let Event::Key(key) = event::read()?
            {
                app.handle_key(key);
            }
            app.tick(Instant::now());
        }
        Ok(())
    })
}
