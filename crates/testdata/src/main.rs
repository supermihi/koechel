use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use testdata::Instance;

/// Test instances: `cargo testdata <command>`.
#[derive(Parser)]
struct Cli {
    /// Instance name (directory under testdata/).
    #[arg(long, short, default_value = "mvp", global = true)]
    instance: String,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Re-fetch the instance's snapshot from the MusicBrainz mirror.
    Fetch {
        #[arg(long, env = "MUSICBRAINZ_DATABASE_URL")]
        database_url: String,
    },
    /// Re-record the MusicBrainz extract of the matching tests
    /// (testdata/matching/extract.json), for the releases it has or those given.
    Extract {
        #[arg(long, env = "MUSICBRAINZ_DATABASE_URL")]
        database_url: String,
        /// Release MBIDs.
        releases: Vec<String>,
    },
    /// Rebuild the instance's database from its snapshot, from scratch.
    Rebuild {
        /// Database path (default: target/instances/<instance>/kv.sqlite).
        #[arg(long)]
        db: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let instance = Instance::new(&cli.instance);
    match cli.command {
        Command::Fetch { database_url } => {
            let m = instance.fetch(&database_url)?;
            eprintln!(
                "fetched {} owned releases into {} ({:?}, MB replication sequence {:?})",
                m.owned_releases.len(),
                instance.snapshot().dir().display(),
                m.counts,
                m.mb_replication_sequence
            );
        }
        Command::Extract { database_url, releases } => {
            let path = testdata::workspace_root().join("testdata/matching/extract.json");
            let mbids = match releases.is_empty() {
                true => koechel::mbdata::recorded_releases(&path)?,
                false => releases.into_iter().collect(),
            };
            koechel::mbdata::record(&database_url, &mbids, &path)?;
            eprintln!("recorded {} releases into {}", mbids.len(), path.display());
        }
        Command::Rebuild { db } => {
            let db = db.unwrap_or_else(|| instance.default_db());
            let s = instance.rebuild(&db)?;
            eprintln!(
                "rebuilt {} from {} owned releases / {} snapshot entities: {} albums, {} performances",
                db.display(),
                s.owned_releases,
                s.snapshot_entities,
                s.albums,
                s.performances
            );
        }
    }
    Ok(())
}

