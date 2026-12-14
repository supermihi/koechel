//! `kv`: the commands that query ([`koechel_term::cli`]), connected by
//! [`koechel::serve::connect`], and those that serve.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use koechel::serve;
use koechel_term::cli;

#[derive(Parser)]
#[command(name = "kv", about = "Köchel query CLI")]
struct Cli {
    #[command(flatten)]
    global: cli::Global,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(flatten)]
    Query(cli::Command),
    /// Serve the HTTP API on --db (spec: `kv openapi`).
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
    let Cli { global, command } = Cli::parse();
    match command {
        Command::Query(command) => cli::run(command, global.json, || serve::connect(global.server, global.db.as_deref())),
        Command::Serve { addr, web } => {
            let db = global.db.ok_or_else(|| anyhow::anyhow!("no database: pass --db or set KOECHEL_DB"))?;
            serve::serve(&db, addr, web.as_deref())
        }
        Command::Openapi => {
            print!("{}", serve::openapi_json());
            Ok(())
        }
    }
}
