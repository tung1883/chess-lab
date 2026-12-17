mod convert;
mod verify;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "lab", about = "Chess lab command line tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert a .cbh database to PGN.
    Convert {
        cbh: PathBuf,
        pgn: PathBuf,
        /// Stop after this many records.
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Check every decoded main line against a cbh2pgn SQLite export.
    Verify { cbh: PathBuf, sqlite: PathBuf },
    /// Print "record<TAB>movetext with variations", for differential tests.
    Dump {
        cbh: PathBuf,
        #[arg(long, default_value_t = 1)]
        from: usize,
        #[arg(long, default_value_t = 1)]
        step: usize,
        #[arg(long, default_value_t = 100)]
        count: usize,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Convert { cbh, pgn, limit } => convert::convert(&cbh, &pgn, limit),
        Command::Verify { cbh, sqlite } => verify::verify(&cbh, &sqlite),
        Command::Dump { cbh, from, step, count } => convert::dump(&cbh, from, step, count),
    }
}
