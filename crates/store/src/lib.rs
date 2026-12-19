//! Compact game store with an index from position (Zobrist hash) to the games that reach it.

mod build;
mod format;
mod links;
mod pgn;
mod query;

pub use build::{build, BuildReport};
pub use cbh::RawMove;
pub use format::{unpack, Record};
pub use links::link;
pub use pgn::{build_file as build_pgn, build_lichess, PgnFilter, LICHESS_FILTER};
pub use query::{Filter, Hit, MoveStat, Stats, Store, GameFilter};

use shakmaty::zobrist::Zobrist64;
use shakmaty::{Chess, EnPassantMode, Position};

/// Positions are indexed up to this many half-moves into a game.
pub const DEFAULT_MAX_PLY: u8 = 60;

pub fn position_hash(pos: &Chess) -> u64 {
    let z: Zobrist64 = pos.zobrist_hash(EnPassantMode::Legal);
    u64::from(z)
}

/// The position a FEN describes: standard chess, or Chess960 when its castling rights need that.
pub fn read_fen(fen: &str) -> Option<Chess> {
    use shakmaty::{fen::Fen, CastlingMode};
    let fen = Fen::from_ascii(fen.trim().as_bytes()).ok()?;
    fen.clone().into_position(CastlingMode::Standard).or_else(|_| fen.into_position(CastlingMode::Chess960)).ok()
}
