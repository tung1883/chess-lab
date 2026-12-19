mod annotations;
mod convert;
mod index;
mod plans;
mod puzzles;
mod verify;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "lab", about = "Chess Lab command line tools")]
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
    /// Build an index from the free Lichess broadcast database: over-the-board tournament games,
    /// downloaded as they are read.
    Lichess {
        out: PathBuf,
        /// Stop early, after this many games.
        #[arg(long)]
        games: Option<usize>,
        #[arg(long, default_value_t = store::LICHESS_FILTER.min_elo)]
        min_elo: u16,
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
    /// Mine tactics puzzles from an index (random games in an Elo range) or from a PGN file.
    Puzzles {
        /// Index folder to sample games from.
        #[arg(long, conflicts_with = "pgn")]
        index: Option<PathBuf>,
        /// Or a PGN file, e.g. your own games.
        #[arg(long)]
        pgn: Option<PathBuf>,
        /// SQLite file the puzzles are saved to.
        #[arg(long, default_value = "puzzles.db")]
        out: PathBuf,
        /// Stop after this many puzzles.
        #[arg(long, default_value_t = 100)]
        count: usize,
        /// fast (depths 5, 8, 12) or thorough (depths 5, 10, 14).
        #[arg(long, default_value = "fast")]
        mode: String,
        #[arg(long, default_value_t = 2200)]
        min_elo: u16,
        #[arg(long, default_value_t = 3000)]
        max_elo: u16,
        /// How many random games to draw from the index.
        #[arg(long, default_value_t = 200_000)]
        games: usize,
        /// Engines at once; default is half the logical cores.
        #[arg(long)]
        workers: Option<usize>,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Stockfish path; default is to look for it.
        #[arg(long)]
        engine: Option<PathBuf>,
        /// Override the mode's search depths and thresholds (for tuning).
        #[arg(long)]
        gate_depth: Option<u32>,
        #[arg(long)]
        gate_gap: Option<f64>,
        /// 0 removes the middle stage.
        #[arg(long)]
        mid_depth: Option<u32>,
        #[arg(long)]
        final_depth: Option<u32>,
        #[arg(long)]
        margin: Option<f64>,
    },
    /// Record which database game each game of an index is, so its annotations can be shown.
    Link { cbh: PathBuf, index: PathBuf },
    /// Read a downloaded lichess_db_puzzle.csv.zst into the app's puzzle file.
    LichessPuzzles { csv: PathBuf, out: PathBuf },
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
        Command::Lichess { out, games, min_elo } => {
            let started = std::time::Instant::now();
            let filter = store::PgnFilter { min_elo, limit: games, ..store::LICHESS_FILTER };
            let report = store::build_lichess(&out, store::DEFAULT_MAX_PLY, filter, &|stage, done, total| {
                eprintln!("{stage}: {done}/{total} after {} s", started.elapsed().as_secs());
            })?;
            println!("kept {} of {} games read, {} positions, {} s", report.games, report.seen, report.positions, started.elapsed().as_secs());
            Ok(())
        }
        Command::Query { index: dir, fen, moves, min_elo, player } => {
            index::query(&dir, fen.as_deref(), moves.as_deref(), store::Filter { min_elo, player, ..Default::default() })
        }
        Command::Plans { index: dir, moves, min_elo, dump_sample } => plans::plans(&dir, &moves, min_elo, dump_sample.as_deref()),
        Command::Structures { index: dir, moves, part, parts, sample } => plans::structures(&dir, &moves, part, parts, sample),
        Command::Check { index: dir, cbh, records, samples } => index::check(&dir, &cbh, records, samples),
        Command::Puzzles { index, pgn, out, count, mode, min_elo, max_elo, games, workers, seed, engine, gate_depth, gate_gap, mid_depth, final_depth, margin } => {
            puzzles::run(index.as_deref(), pgn.as_deref(), &out, count, &mode, min_elo, max_elo, games, workers, seed, engine.as_deref(), [gate_depth.map(f64::from), gate_gap, mid_depth.map(f64::from), final_depth.map(f64::from), margin])
        }
        Command::Link { cbh, index } => store::link(&cbh, &index, &|stage, done, total| eprint!("\r{stage} {done}/{total}")),
        Command::LichessPuzzles { csv, out } => {
            let n = analysis::lichess::import(std::fs::File::open(csv)?, &out, &|n| eprint!("\r{n} puzzles"))?;
            println!("\n{n} puzzles in {}", out.display());
            Ok(())
        }
        Command::CheckAnnotations { cbh } => annotations::check(&cbh),
        Command::Dump { cbh, from, step, count } => convert::dump(&cbh, from, step, count),
    }
}
