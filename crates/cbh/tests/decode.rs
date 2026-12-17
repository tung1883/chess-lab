//! Games are built byte by byte with the inverse of the decoder's tables.

use cbh::{decode, movetext, Setup, Tree};
use shakmaty::Chess;

#[path = "../src/tables.rs"]
#[allow(dead_code)]
mod tables;

// piece kinds in the move table
const KING: u8 = 0;
const KNIGHT: u8 = 2;
const BISHOP: u8 = 3;
const ROOK: u8 = 4;
const PAWN: u8 = 5;

/// Builds the obfuscated byte stream: each byte is the code plus the number of moves so far.
#[derive(Default)]
struct Encoder {
    bytes: Vec<u8>,
    count: u8,
}

impl Encoder {
    /// Steps are board steps, except for pawns, which are from the mover's point of view.
    fn mv(mut self, kind: u8, nr: u8, dx: i8, dy: i8) -> Self {
        let code = tables::MOVES.iter().position(|&m| m == Some((kind, nr, dx, dy))).expect("no such move code") as u8;
        self.bytes.push(code.wrapping_add(self.count));
        self.count = self.count.wrapping_add(1);
        self
    }
    fn null(mut self) -> Self {
        self.bytes.push(0xAAu8.wrapping_add(self.count));
        self.count = self.count.wrapping_add(1);
        self
    }
    fn mark(mut self, token: u8) -> Self {
        self.bytes.push(token.wrapping_add(self.count));
        self
    }
    fn tree(self) -> Tree {
        decode(&self.mark(0x0C).bytes, Setup::initial(), true).unwrap()
    }
}

fn text(tree: &Tree) -> String {
    movetext(&Chess::default(), tree, true).unwrap()
}

#[test]
fn moves_and_capture() {
    let t = Encoder::default().mv(PAWN, 4, 0, 2).mv(PAWN, 3, 0, 2).mv(PAWN, 4, -1, 1).tree();
    assert_eq!(text(&t), "1. e4 d5 2. exd5");
    assert!(t.truncated.is_none());
}

#[test]
fn variation_restores_the_board() {
    let t = Encoder::default()
        .mv(PAWN, 4, 0, 2)
        .mark(0xDC) // main line up to 0x0C, then the alternative
        .mv(PAWN, 4, 0, 2)
        .mv(KNIGHT, 1, -1, 2)
        .mark(0x0C)
        .mv(PAWN, 2, 0, 2)
        .tree();
    assert_eq!(text(&t), "1. e4 e5 ( 1... c5 ) 2. Nf3");
}

#[test]
fn castling_moves_the_rook() {
    let t = Encoder::default()
        .mv(KNIGHT, 1, -1, 2)
        .mv(KNIGHT, 1, -1, -2)
        .mv(PAWN, 6, 0, 1)
        .mv(PAWN, 6, 0, 1)
        .mv(BISHOP, 1, 1, 1)
        .mv(BISHOP, 1, 1, 7)
        .mv(KING, 0, 2, 0)
        .mv(KING, 0, 2, 0)
        .mv(ROOK, 1, 7, 0) // the rook that castled, one file back
        .tree();
    assert_eq!(text(&t), "1. Nf3 Nf6 2. g3 g6 3. Bg2 Bg7 4. O-O O-O 5. Re1");
}

#[test]
fn null_move_advances_the_move_number() {
    let t = Encoder::default().mv(PAWN, 4, 0, 2).null().mv(PAWN, 3, 0, 2).tree();
    assert_eq!(text(&t), "1. e4 -- 2. d4");
}

#[test]
fn start_position_bits() {
    let mut bits = [0u8; 24];
    bits[0] = 0b1000_1000; // white king on a1, everything else empty
    let setup = Setup::from_bits(&bits).unwrap();
    assert_eq!(setup.letters()[0], Some('K'));
    assert_eq!(setup.letters().iter().flatten().count(), 1);
}
