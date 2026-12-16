//! `kv`: the commands that are API clients ([`koechel_term::cli`]), connected by
//! [`koechel::serve::connect`], and those that serve.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use koechel::mbdata::Source;
use koechel::serve::{self, Databases};
use koechel_term::cli;

#[derive(Parser)]
#[command(name = "kv", about = "Köchel query CLI")]
struct Cli {
    #[command(flatten)]
    global: cli::Global,
    /// Collection database, for `inventory`, `match` and `serve`; default:
    /// `koechel/collection.sqlite` in the user's data directory.
    #[arg(long, env = "KOECHEL_COLLECTION", global = true)]
    collection: Option<PathBuf>,
    /// MusicBrainz database, for `match run` and `serve`.
    #[arg(long, env = "MUSICBRAINZ_DATABASE_URL", global = true, hide_env_values = true)]
    mb: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(flatten)]
    Client(cli::Command),
    /// Serve the HTTP API on --db and --collection (spec: `kv openapi`).
    Serve {
        /// Address to listen on.
        #[arg(long, default_value = "127.0.0.1:7878")]
        addr: std::net::SocketAddr,
        /// Directory of a built web frontend to serve as well.
        #[arg(long)]
        web: Option<PathBuf>,
        /// Directory of the cover images; default: `koechel/covers` in the
        /// user's cache directory.
        #[arg(long, env = "KOECHEL_COVERS")]
        covers: Option<PathBuf>,
    },
    /// Print the OpenAPI spec of the HTTP API (as committed in
    /// crates/api/openapi.json).
    Openapi,
}

fn main() -> Result<()> {
    let Cli { global, collection, mb, command } = Cli::parse();
    let collection = collection.or_else(default_collection);
    let mb = mb.filter(|u| !u.is_empty()).map(Source::Mirror);
    match command {
        Command::Client(command) => {
            // A command gets only the databases it uses: an in-process server
            // checks all it is given.
            let dbs = match command {
                cli::Command::Inventory { .. } => Databases { collection, ..Default::default() },
                cli::Command::Match { .. } => Databases { collection, mb, ..Default::default() },
                _ => Databases { db: global.db, ..Default::default() },
            };
            cli::run(command, global.json, || serve::connect(global.server, &dbs))
        }
        Command::Serve { addr, web, covers } => {
            let covers = covers.or_else(koechel::covers::default_dir);
            let dbs = Databases { db: global.db, collection, mb, covers };
            serve::serve(&dbs, addr, web.as_deref())
        }
        Command::Openapi => {
            print!("{}", serve::openapi_json());
            Ok(())
        }
    }
}

fn default_collection() -> Option<PathBuf> {
    let data = match std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".local/share"),
    };
    Some(data.join("koechel/collection.sqlite"))
}
