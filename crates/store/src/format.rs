//! On-disk layout. All integers little-endian.
//!
//!   games.bin   one 32-byte record per game
//!   moves.bin   2 bytes per ply of the main line
//!   starts.tsv  "game<TAB>fen" for games that do not start from the normal position
//!   players.cbp, events.cbt   name tables copied from the source database
//!   pos/NNN.bin (hash u64, game<<8 | ply) sorted; NNN = top 10 bits of the hash
//!   meta.txt    written last: its presence means the build finished

use cbh::{Promotion, RawMove};

pub const GAME_RECORD: usize = 32;
pub const ENTRY: usize = 12;
pub const BUCKETS: usize = 1024;
pub const MAX_GAMES: usize = 1 << 24;

pub fn bucket(hash: u64) -> usize {
    (hash >> 54) as usize
}

#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub moves_at: u64, // in plies
    pub plies: u16,
    pub white: u32,
    pub black: u32,
    pub event: u32,
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub result: u8, // 0 white, 1 draw, 2 black, 3 unknown
    pub white_elo: u16,
    pub black_elo: u16,
    pub eco: u16, // 0 = none, else 1 + A00..E99
}

impl Record {
    pub fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.moves_at.to_le_bytes()[..5]);
        out.extend_from_slice(&self.plies.to_le_bytes());
        out.extend_from_slice(&self.white.to_le_bytes()[..3]);
        out.extend_from_slice(&self.black.to_le_bytes()[..3]);
        out.extend_from_slice(&self.event.to_le_bytes()[..3]);
        out.extend_from_slice(&self.year.to_le_bytes());
        out.extend_from_slice(&[self.month, self.day, self.result]);
        out.extend_from_slice(&self.white_elo.to_le_bytes());
        out.extend_from_slice(&self.black_elo.to_le_bytes());
        out.extend_from_slice(&self.eco.to_le_bytes());
        out.resize(out.len() + GAME_RECORD - 27, 0); // 27 bytes of fields, then padding
    }

    pub fn read(b: &[u8]) -> Record {
        let u16le = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        let u24 = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], 0]);
        Record {
            moves_at: u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], 0, 0, 0]),
            plies: u16le(5),
            white: u24(7),
            black: u24(10),
            event: u24(13),
            year: u16le(16),
            month: b[18],
            day: b[19],
            result: b[20],
            white_elo: u16le(21),
            black_elo: u16le(23),
            eco: u16le(25),
        }
    }
}

pub const NULL_MOVE: u16 = 0xFFFF;

pub fn pack(m: RawMove) -> u16 {
    match m {
        RawMove::Null => NULL_MOVE,
        RawMove::Normal { from, to, promotion } => {
            let p = match promotion {
                None => 0,
                Some(Promotion::Queen) => 1,
                Some(Promotion::Rook) => 2,
                Some(Promotion::Bishop) => 3,
                Some(Promotion::Knight) => 4,
            };
            from as u16 | (to as u16) << 6 | p << 12
        }
    }
}

pub fn unpack(v: u16) -> RawMove {
    if v == NULL_MOVE {
        return RawMove::Null;
    }
    let promotion = match v >> 12 {
        1 => Some(Promotion::Queen),
        2 => Some(Promotion::Rook),
        3 => Some(Promotion::Bishop),
        4 => Some(Promotion::Knight),
        _ => None,
    };
    RawMove::Normal { from: (v & 63) as u8, to: ((v >> 6) & 63) as u8, promotion }
}
