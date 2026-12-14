//! `kv tui`: the keyboard-driven terminal UI (decision D24). All data
//! comes from the HTTP API (D23) through [`koechel_api::client::Client`].

pub mod app;
pub mod ui;

use std::time::{Duration, Instant};

use anyhow::Result;
use koechel_api::Query;
use koechel_api::client::Client;
use ratatui::crossterm::event::{self, Event};

pub use app::App;

/// Run the UI on `client`, starting from `query`, until the user quits.
pub fn run(client: Client, query: Query) -> Result<()> {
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
