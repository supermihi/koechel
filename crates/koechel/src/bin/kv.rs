//! `kv`: the commands that are API clients ([`koechel_term::cli`]), connected by
//! [`koechel::serve::connect`], and those that serve.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use koechel::{mbdata, subgraph};
use koechel::serve::{self, Databases};
use koechel_term::cli;

#[derive(Parser)]
#[command(name = "kv", about = "Köchel query CLI")]
struct Cli {
    #[command(flatten)]
    global: cli::Global,
    /// MusicBrainz database, for `match run`, `update`, `release`, `project` and `serve`.
    #[arg(long, env = "MUSICBRAINZ_DATABASE_URL", global = true, hide_env_values = true)]
    mb: Option<String>,
    /// Directory of the cover images, for `release` and `serve`; default:
    /// `koechel/covers` in the user's cache directory.
    #[arg(long, env = "KOECHEL_COVERS", global = true)]
    covers: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(flatten)]
    Client(cli::Command),
    /// Serve the HTTP API on the databases in --home (spec: `kv openapi`).
    Serve {
        /// Address to listen on.
        #[arg(long, default_value = "127.0.0.1:7878")]
        addr: std::net::SocketAddr,
        /// Directory of a built web frontend to serve as well.
        #[arg(long)]
        web: Option<PathBuf>,
    },
    /// Print the OpenAPI spec of the HTTP API (as committed in
    /// crates/api/openapi.json).
    Openapi,
}

fn main() -> Result<()> {
    let Cli { global, mb, covers, command } = Cli::parse();
    let covers = covers.or_else(koechel::covers::default_dir);
    let home = global.home.or_else(default_home);
    let db = home.as_ref().map(|h| h.join("kv.sqlite"));
    let collection = home.as_ref().map(|h| h.join("collection.sqlite"));
    let url = mb.filter(|u| !u.is_empty());
    let subgraph = url.clone().map(subgraph::Source::Mirror);
    let mb = url.map(mbdata::Source::Mirror);
    match command {
        Command::Client(command) => {
            // A command gets only the databases it uses: an in-process server
            // checks all it is given.
            let dbs = match command {
                cli::Command::Inventory { .. } => Databases { collection, ..Default::default() },
                cli::Command::Match { .. } => Databases { collection, mb, ..Default::default() },
                cli::Command::Update { .. } => Databases { collection, mb, ..Default::default() },
                cli::Command::Release { .. } => Databases { db, collection, mb, subgraph, covers },
                cli::Command::Project | cli::Command::Sync { .. } => Databases { db, collection, subgraph, ..Default::default() },
                _ => Databases { db, ..Default::default() },
            };
            cli::run(command, global.json, || serve::connect(global.server, &dbs))
        }
        Command::Serve { addr, web } => {
            let dbs = Databases { db, collection, mb, subgraph, covers };
            serve::serve(&dbs, addr, web.as_deref())
        }
        Command::Openapi => {
            print!("{}", serve::openapi_json());
            Ok(())
        }
    }
}

fn default_home() -> Option<PathBuf> {
    let data = match std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".local/share"),
    };
    Some(data.join("koechel"))
}
