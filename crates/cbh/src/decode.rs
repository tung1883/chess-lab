//! Move decoding. ChessBase does not store squares: it stores "which piece of a kind moved, by
//! how much", so the decoder keeps its own board with numbered pieces. The bookkeeping mirrors
//! cbh2pgn exactly, including its quirk of leaving an en-passant-captured pawn behind.

use crate::tables::{DEOBFUSCATE, MOVES};

/// A move as squares (0 = a1, 1 = b1 … 63 = h8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawMove {
    Null,
    Normal { from: u8, to: u8, promotion: Option<Promotion> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Promotion { Queen, Rook, Bishop, Knight }

/// Variation tree. Node 0 is the start position; `children[0]` is the main continuation.
#[derive(Debug)]
pub struct Node {
    pub mv: RawMove,
    pub children: Vec<u32>,
}

#[derive(Debug)]
pub struct Tree {
    pub nodes: Vec<Node>,
    /// Set when decoding stopped early; the moves up to that point are kept.
    pub truncated: Option<&'static str>,
}

impl Tree {
    pub fn mainline(&self) -> impl Iterator<Item = RawMove> + '_ {
        std::iter::successors(self.nodes[0].children.first(), |&&n| self.nodes[n as usize].children.first())
            .map(|&n| self.nodes[n as usize].mv)
    }
}

// piece types, in cbh2pgn's numbering
const W_QUEEN: u8 = 1;
const W_KNIGHT: u8 = 2;
const W_BISHOP: u8 = 3;
const W_ROOK: u8 = 4;
const B_QUEEN: u8 = 5;
const B_KNIGHT: u8 = 6;
const B_BISHOP: u8 = 7;
const B_ROOK: u8 = 8;
const W_KING: u8 = 9;
const B_KING: u8 = 10;
const W_PAWN: u8 = 11;
const B_PAWN: u8 = 12;

/// The decoder's board: cells indexed by file*8+rank, each (piece type, piece number), and the
/// inverse map from (type, number) to cell.
#[derive(Clone)]
pub struct Setup {
    cells: [(u8, u8); 64],
    pieces: [[Option<u8>; 8]; 13],
}

impl Setup {
    fn empty() -> Setup {
        Setup { cells: [(0, 0); 64], pieces: [[None; 8]; 13] }
    }

    fn add(&mut self, piece: u8, cell: u8) {
        let kind = piece as usize;
        let nr = if piece == W_KING || piece == B_KING {
            0
        } else {
            match self.pieces[kind].iter().position(Option::is_none) {
                Some(n) => n,
                None => return,
            }
        };
        self.pieces[kind][nr] = Some(cell);
        self.cells[cell as usize] = (piece, nr as u8);
    }

    pub fn initial() -> Setup {
        let mut s = Setup::empty();
        const BACK: [u8; 8] = [W_ROOK, W_KNIGHT, W_BISHOP, W_QUEEN, W_KING, W_BISHOP, W_KNIGHT, W_ROOK];
        for (file, &p) in BACK.iter().enumerate() {
            let f = file as u8 * 8;
            let black = if p == W_KING { B_KING } else { p + 4 };
            s.add(p, f);
            s.add(W_PAWN, f + 1);
            s.add(B_PAWN, f + 6);
            s.add(black, f + 7);
        }
        s
    }

    /// Parses the 24-byte position bit stream of a set-up game: 64 squares a1, a2 … h8, each
    /// either a 0 bit (empty) or a 5-bit piece code.
    pub fn from_bits(bytes: &[u8]) -> Option<Setup> {
        let bit = |i: usize| bytes[i / 8] >> (7 - i % 8) & 1;
        let (mut s, mut i, mut cell) = (Setup::empty(), 0, 0u8);
        while i < bytes.len() * 8 && cell < 64 {
            if bit(i) == 0 {
                i += 1;
            } else {
                if i + 5 > bytes.len() * 8 {
                    return None;
                }
                let code = (i..i + 5).fold(0u8, |v, j| v << 1 | bit(j));
                let piece = match code {
                    0b10001 => W_KING,
                    0b10010 => W_QUEEN,
                    0b10011 => W_KNIGHT,
                    0b10100 => W_BISHOP,
                    0b10101 => W_ROOK,
                    0b10110 => W_PAWN,
                    0b11001 => B_KING,
                    0b11010 => B_QUEEN,
                    0b11011 => B_KNIGHT,
                    0b11100 => B_BISHOP,
                    0b11101 => B_ROOK,
                    0b11110 => B_PAWN,
                    _ => return None,
                };
                s.add(piece, cell);
                i += 5;
            }
            cell += 1;
        }
        Some(s)
    }

    /// Piece letter (FEN) per square index a1..h8.
    pub fn letters(&self) -> [Option<char>; 64] {
        let mut out = [None; 64];
        for (cell, &(p, _)) in self.cells.iter().enumerate() {
            let c = match p {
                0 => continue,
                W_QUEEN => 'Q', W_KNIGHT => 'N', W_BISHOP => 'B', W_ROOK => 'R', W_KING => 'K', W_PAWN => 'P',
                B_QUEEN => 'q', B_KNIGHT => 'n', B_BISHOP => 'b', B_ROOK => 'r', B_KING => 'k', _ => 'p',
            };
            out[cell / 8 + cell % 8 * 8] = Some(c);
        }
        out
    }

    /// Lifts the piece off the target square: later pieces of its kind move down one number.
    fn capture(&mut self, target: u8) {
        let (piece, nr) = self.cells[target as usize];
        if !(W_QUEEN..=B_ROOK).contains(&piece) {
            return;
        }
        let list = &mut self.pieces[piece as usize];
        for n in nr as usize..7 {
            list[n] = list[n + 1];
        }
        list[7] = None;
        for c in self.cells.iter_mut() {
            if c.0 == piece && c.1 > nr {
                c.1 -= 1;
            }
        }
    }

    fn rook_hop(&mut self, rook: u8, from: u8, to: u8) {
        self.cells[from as usize] = (0, 0);
        if let Some(n) = self.pieces[rook as usize].iter().position(|&s| s == Some(from)) {
            self.pieces[rook as usize][n] = Some(to);
            self.cells[to as usize] = (rook, n as u8);
        }
    }

    fn one_byte(&mut self, token: u8, white: bool) -> Result<Option<RawMove>, &'static str> {
        let Some((kind, nr, mut dx, mut dy)) = MOVES[token as usize] else { return Ok(None) };
        let piece = match (kind, white) {
            (0, true) => W_KING, (0, false) => B_KING,
            (5, true) => W_PAWN, (5, false) => B_PAWN,
            (k, true) => k, (k, false) => k + 4,
        };
        let from = self.pieces[piece as usize][nr as usize].ok_or("move of a piece that is not on the board")?;
        if piece == B_PAWN {
            dx = -dx; // pawn steps are stored from the mover's point of view
            dy = -dy;
        }
        let x = ((from / 8) as i8 + dx).rem_euclid(8) as u8;
        let y = ((from % 8) as i8 + dy).rem_euclid(8) as u8;
        let to = x * 8 + y;
        self.cells[from as usize] = (0, 0);
        self.capture(to);
        self.cells[to as usize] = (piece, nr);
        self.pieces[piece as usize][nr as usize] = Some(to);
        if (piece == W_KING || piece == B_KING) && (token == 0x76 || token == 0xB5) {
            let (rook, rank) = if piece == W_KING { (W_ROOK, 0) } else { (B_ROOK, 7) };
            if token == 0x76 {
                self.rook_hop(rook, 7 * 8 + rank, 5 * 8 + rank);
            } else {
                self.rook_hop(rook, rank, 3 * 8 + rank);
            }
        }
        Ok(Some(RawMove::Normal { from: square(from), to: square(to), promotion: None }))
    }

    fn two_byte(&mut self, word: u16) -> Result<RawMove, &'static str> {
        // the encoded squares are file-major, like the cells
        let from = (word & 0x3F) as u8;
        let to = ((word >> 6) & 0x3F) as u8;
        let code = (word >> 12) & 0x3;
        let (piece, nr) = self.cells[from as usize];
        self.cells[from as usize] = (0, 0);
        self.capture(to);
        let mut promotion = None;
        if piece == W_PAWN || piece == B_PAWN {
            let last = if piece == W_PAWN { 7 } else { 0 };
            if to % 8 == last {
                let (p, promoted) = match code {
                    0 => (Promotion::Queen, W_QUEEN),
                    1 => (Promotion::Rook, W_ROOK),
                    2 => (Promotion::Bishop, W_BISHOP),
                    _ => (Promotion::Knight, W_KNIGHT),
                };
                let promoted = if piece == W_PAWN { promoted } else { promoted + 4 };
                let free = self.pieces[promoted as usize].iter().position(Option::is_none).unwrap_or(7);
                self.pieces[promoted as usize][free] = Some(to);
                self.cells[to as usize] = (promoted, free as u8);
                promotion = Some(p);
            }
        } else if piece == 0 {
            return Err("two-byte move from an empty square");
        } else {
            self.cells[to as usize] = (piece, nr);
            let n = if piece == W_KING || piece == B_KING { 0 } else { nr as usize };
            self.pieces[piece as usize][n] = Some(to);
        }
        Ok(RawMove::Normal { from: square(from), to: square(to), promotion })
    }
}

/// file*8+rank to the usual rank*8+file.
fn square(cell: u8) -> u8 {
    cell / 8 + cell % 8 * 8
}

/// Decodes the move bytes of one game.
pub fn decode(bytes: &[u8], setup: Setup, white_to_move: bool) -> Result<Tree, &'static str> {
    let mut tree = Tree { nodes: vec![Node { mv: RawMove::Null, children: Vec::new() }], truncated: None };
    let mut stack: Vec<(u32, bool, Setup)> = Vec::new();
    let (mut board, mut white, mut node, mut count, mut i) = (setup, white_to_move, 0u32, 0u8, 0usize);

    let add = |tree: &mut Tree, parent: u32, mv: RawMove| {
        let id = tree.nodes.len() as u32;
        tree.nodes.push(Node { mv, children: Vec::new() });
        tree.nodes[parent as usize].children.push(id);
        id
    };

    while i < bytes.len() {
        let token = bytes[i].wrapping_sub(count);
        if !matches!(token, 0x29 | 0xDC | 0x0C | 0x9F) {
            count = count.wrapping_add(1);
        }
        match token {
            0x9F => {} // filler
            0xAA => {
                node = add(&mut tree, node, RawMove::Null);
                white = !white;
            }
            0x29 => {
                let (Some(&a), Some(&b)) = (bytes.get(i + 1), bytes.get(i + 2)) else {
                    return Err("game ends inside a two-byte move");
                };
                let word = u16::from_be_bytes([
                    DEOBFUSCATE[a.wrapping_sub(count) as usize],
                    DEOBFUSCATE[b.wrapping_sub(count) as usize],
                ]);
                match board.two_byte(word) {
                    Ok(mv) => node = add(&mut tree, node, mv),
                    Err(e) => {
                        tree.truncated = Some(e);
                        break;
                    }
                }
                white = !white;
                count = count.wrapping_add(1);
                i += 3;
                continue;
            }
            0xDC => stack.push((node, white, board.clone())), // a variation follows
            0x0C => {
                // every game ends with 0x0C; only an earlier one closes a variation
                if i + 1 < bytes.len() {
                    let Some(saved) = stack.pop() else { return Err("variation end without a start") };
                    (node, white, board) = saved;
                }
            }
            _ => match board.one_byte(token, white) {
                Ok(Some(mv)) => {
                    node = add(&mut tree, node, mv);
                    white = !white;
                }
                Ok(None) => {}
                Err(e) => {
                    tree.truncated = Some(e);
                    break;
                }
            },
        }
        i += 1;
    }
    Ok(tree)
}
