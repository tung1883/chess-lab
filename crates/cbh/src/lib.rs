//! Reader for ChessBase databases (.cbh headers, .cbg games, .cbp players, .cbt tournaments,
//! .cba annotations).

mod annotations;
mod decode;
mod pgn;
mod records;
mod tables;

pub use annotations::{read as read_annotations, Annotation, Note};
pub use decode::{decode, Node, Promotion, RawMove, Setup, Tree};
pub use pgn::{annotated_movetext, from_move, movetext, to_move};
pub use records::{eco_name, player_name, tournament, GameResult, Header, HEADER_RECORD};

use anyhow::{Context, Result};
use memmap2::Mmap;
use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess, PositionError};
use std::fs::File;
use std::path::Path;

pub struct Database {
    cbh: Mmap,
    cbg: Mmap,
    cba: Option<Mmap>,
    // small, randomly accessed: read whole instead of paging in
    cbp: Vec<u8>,
    cbt: Vec<u8>,
}

/// Why a record did not yield a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    NotAGame,
    Deleted,
    NotEncoded,
    Chess960,
    SpecialEncoding,
    Corrupt(&'static str),
}

pub struct Game {
    /// Start position; `None` for the normal one.
    pub fen: Option<String>,
    pub start: Chess,
    pub tree: Tree,
}

impl Database {
    /// `path` is the .cbh file; the other files sit next to it.
    pub fn open(path: &Path) -> Result<Database> {
        let map = |ext: &str| -> Result<Mmap> {
            let p = path.with_extension(ext);
            let f = File::open(&p).with_context(|| format!("cannot open {}", p.display()))?;
            // SAFETY: the database is only read; ChessBase must not rewrite it while mapped.
            Ok(unsafe { Mmap::map(&f)? })
        };
        let read = |ext: &str| {
            let p = path.with_extension(ext);
            std::fs::read(&p).with_context(|| format!("cannot read {}", p.display()))
        };
        Ok(Database { cbh: map("cbh")?, cbg: map("cbg")?, cba: map("cba").ok(), cbp: read("cbp")?, cbt: read("cbt")? })
    }

    /// Number of records, including record 0 (the file header).
    pub fn len(&self) -> usize { self.cbh.len() / HEADER_RECORD }

    pub fn is_empty(&self) -> bool { self.len() <= 1 }

    pub fn header(&self, i: usize) -> Header<'_> {
        Header(&self.cbh[i * HEADER_RECORD..(i + 1) * HEADER_RECORD])
    }

    /// Comments and drawings of record `i`. `None` if the block is damaged.
    pub fn annotations(&self, i: usize) -> Option<Vec<Annotation>> {
        match &self.cba {
            Some(cba) => read_annotations(cba, self.header(i).annotation_offset(), i),
            None => Some(Vec::new()),
        }
    }

    pub fn player(&self, id: u32) -> String { player_name(&self.cbp, id) }

    pub fn tournament(&self, id: u32) -> (String, String) { tournament(&self.cbt, id) }

    pub fn game(&self, header: Header<'_>) -> Result<Game, Skip> {
        if !header.is_game() {
            return Err(Skip::NotAGame);
        }
        if header.is_deleted() {
            return Err(Skip::Deleted);
        }
        let off = header.game_offset();
        let word = self.cbg.get(off..off + 4).ok_or(Skip::Corrupt("game offset out of range"))?;
        let info = u32::from_be_bytes(word.try_into().unwrap());
        if info & 0x8000_0000 != 0 {
            return Err(Skip::NotEncoded);
        }
        if info & 0x0A00_0000 != 0 {
            return Err(Skip::Chess960);
        }
        if info & 0x0400_0000 != 0 {
            return Err(Skip::SpecialEncoding);
        }
        let data = self.cbg.get(off..off + (info & 0x00FF_FFFF) as usize).ok_or(Skip::Corrupt("game past end of file"))?;
        let set_up = info & 0x4000_0000 != 0;
        if !set_up {
            let body = data.get(4..).ok_or(Skip::Corrupt("game too short"))?;
            let tree = decode(body, Setup::initial(), true).map_err(Skip::Corrupt)?;
            return Ok(Game { fen: None, start: Chess::default(), tree });
        }
        if data.len() < 32 {
            return Err(Skip::Corrupt("set-up game too short"));
        }
        let (flags, castle, move_no) = (data[5], data[6], data[7]);
        let setup = Setup::from_bits(&data[8..32]).ok_or(Skip::Corrupt("bad start position"))?;
        let black = flags & 0x10 != 0;
        let fen = start_fen(&setup, black, castle, flags & 0x7, move_no);
        let start: Chess = Fen::from_ascii(fen.as_bytes())
            .map_err(|_| Skip::Corrupt("bad start FEN"))?
            .into_position(CastlingMode::Standard)
            .or_else(PositionError::ignore_invalid_castling_rights)
            .or_else(PositionError::ignore_invalid_ep_square)
            .or_else(PositionError::ignore_too_much_material)
            .map_err(|_| Skip::Corrupt("impossible start position"))?;
        let tree = decode(&data[32..], setup, !black).map_err(Skip::Corrupt)?;
        Ok(Game { fen: Some(fen), start, tree })
    }
}

fn start_fen(setup: &Setup, black: bool, castle: u8, ep_file: u8, move_no: u8) -> String {
    let letters = setup.letters();
    let mut fen = String::new();
    for rank in (0..8).rev() {
        let mut empty = 0;
        for file in 0..8 {
            match letters[rank * 8 + file] {
                None => empty += 1,
                Some(c) => {
                    if empty > 0 {
                        fen.push_str(&empty.to_string());
                        empty = 0;
                    }
                    fen.push(c);
                }
            }
        }
        if empty > 0 {
            fen.push_str(&empty.to_string());
        }
        if rank > 0 {
            fen.push('/');
        }
    }
    fen.push_str(if black { " b " } else { " w " });
    let rights: String = [(2, 'K'), (1, 'Q'), (8, 'k'), (4, 'q')].iter().filter(|(m, _)| castle & m != 0).map(|p| p.1).collect();
    fen.push_str(if rights.is_empty() { "-" } else { &rights });
    if ep_file > 0 {
        fen.push_str(&format!(" {}{}", (b'a' + ep_file - 1) as char, if black { 3 } else { 6 }));
    } else {
        fen.push_str(" -");
    }
    fen.push_str(&format!(" 0 {}", move_no.max(1)));
    fen
}
