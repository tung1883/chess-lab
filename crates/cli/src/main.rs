mod annotations;
mod convert;
mod index;
mod plans;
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
    /// Build the game store and position index.
    Index {
        cbh: PathBuf,
        out: PathBuf,
        #[arg(long, default_value_t = store::DEFAULT_MAX_PLY)]
        max_ply: u8,
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Games and next moves at a position.
    Query {
        index: PathBuf,
        #[arg(long)]
        fen: Option<String>,
        /// SAN moves from the start, e.g. "e4 c5 Nf3".
        #[arg(long)]
        moves: Option<String>,
        #[arg(long, default_value_t = 0)]
        min_elo: u16,
        #[arg(long)]
        player: Option<String>,
    },
    /// Both sides' plans at a position, as JSON.
    Plans {
        index: PathBuf,
        /// SAN moves from the start.
        #[arg(long, default_value = "")]
        moves: String,
        #[arg(long, default_value_t = 2200)]
        min_elo: u16,
        /// Also write the sampled games, for comparison with another implementation.
        #[arg(long)]
        dump_sample: Option<PathBuf>,
    },
    /// Pawn-structure groups at a position, as JSON.
    Structures {
        index: PathBuf,
        #[arg(long, default_value = "")]
        moves: String,
        /// Use the i-th of n disjoint parts of the games, to test stability.
        #[arg(long, default_value_t = 0)]
        part: usize,
        #[arg(long, default_value_t = 1)]
        parts: usize,
        #[arg(long, default_value_t = analysis::explore::STRUCTURE_SAMPLE)]
        sample: usize,
    },
    /// Check the index against a brute-force replay.
    Check {
        index: PathBuf,
        cbh: PathBuf,
        #[arg(long, default_value_t = 100_000)]
        records: usize,
        #[arg(long, default_value_t = 2000)]
        samples: usize,
    },
    /// Check how annotations line up with the moves they belong to.
    CheckAnnotations { cbh: PathBuf },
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
        Command::Index { cbh, out, max_ply, limit } => index::index(&cbh, &out, max_ply, limit),
        Command::Query { index: dir, fen, moves, min_elo, player } => {
            index::query(&dir, fen.as_deref(), moves.as_deref(), store::Filter { min_elo, player, ..Default::default() })
        }
        Command::Plans { index: dir, moves, min_elo, dump_sample } => plans::plans(&dir, &moves, min_elo, dump_sample.as_deref()),
        Command::Structures { index: dir, moves, part, parts, sample } => plans::structures(&dir, &moves, part, parts, sample),
        Command::Check { index: dir, cbh, records, samples } => index::check(&dir, &cbh, records, samples),
        Command::CheckAnnotations { cbh } => annotations::check(&cbh),
        Command::Dump { cbh, from, step, count } => convert::dump(&cbh, from, step, count),
    }
}
