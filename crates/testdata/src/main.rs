use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use testdata::Instance;

/// Test instances: `cargo testdata <command>`.
#[derive(Parser)]
struct Cli {
    /// Instance name (directory under testdata/).
    #[arg(long, short, default_value = "reference", global = true)]
    instance: String,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Re-fetch the instance's extract from the MusicBrainz mirror, and
    /// download the cover images that are missing.
    Fetch {
        #[arg(long, env = "MUSICBRAINZ_DATABASE_URL")]
        database_url: String,
        #[command(flatten)]
        covers: CoverArgs,
    },
    /// Download the cover images of the instance's albums that are missing
    /// (from the Cover Art Archive; needs no mirror).
    Covers {
        #[command(flatten)]
        covers: CoverArgs,
    },
    /// Re-record the MusicBrainz extract of the matching tests
    /// (testdata/matching/extract.json), for the releases it has or those given.
    Extract {
        #[arg(long, env = "MUSICBRAINZ_DATABASE_URL")]
        database_url: String,
        /// Release MBIDs.
        releases: Vec<String>,
    },
    /// Rebuild the instance's database from its extract, from scratch.
    Rebuild {
        /// Database path (default: target/instances/<instance>/kv.sqlite).
        #[arg(long)]
        db: Option<PathBuf>,
    },
}

#[derive(clap::Args)]
struct CoverArgs {
    /// Directory for the images; default: `koechel/covers` in the user's
    /// cache directory.
    #[arg(long = "covers", env = "KOECHEL_COVERS")]
    dir: Option<PathBuf>,
    /// Also list the images that are there already.
    #[arg(long, short)]
    verbose: bool,
}

fn download(instance: &Instance, covers: CoverArgs) -> Result<()> {
    let dir = covers.dir.or_else(koechel::covers::default_dir).context("no cache directory: pass --covers")?;
    let d = koechel::covers::download(&instance.extract().read(&instance.owned()?)?, &dir, covers.verbose)?;
    eprintln!("covers in {}: {} downloaded, {} already there, {} failed", dir.display(), d.new, d.present, d.failed);
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let instance = Instance::new(&cli.instance);
    match cli.command {
        Command::Covers { covers } => download(&instance, covers)?,
        Command::Fetch { database_url, covers } => {
            let m = instance.fetch(&database_url)?;
            eprintln!(
                "fetched {} owned releases into {} ({:?}, MB replication sequence {:?})",
                m.owned_releases.len(),
                instance.extract().dir().display(),
                m.counts,
                m.mb_replication_sequence
            );
            download(&instance, covers)?;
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
                "rebuilt {} from {} owned releases / {} MB entities: {} albums, {} recordings",
                db.display(),
                s.owned_releases,
                s.entities,
                s.albums,
                s.recordings
            );
        }
    }
    Ok(())
}

