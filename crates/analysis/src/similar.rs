//! Positions that share an idea: nearly the same pawns, and the same kind of moves afterwards,
//! also with the colours swapped or the wings mirrored.

use rayon::prelude::*;
use serde::Serialize;
use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::{Chess, Color, EnPassantMode, Move, Position, Role};
use std::collections::HashSet;
use store::Store;

/// Half-moves looked ahead for the plan's moves.
const AHEAD: usize = 20;
const MIN_ELO: u16 = 2400;
/// Pawn squares that may differ.
const MAX_DIFF: u32 = 4;
const SHOWN: usize = 12;

#[derive(Serialize)]
pub struct Match {
    pub id: u32,
    pub ply: usize,
    pub white: String,
    pub black: String,
    pub white_elo: u16,
    pub black_elo: u16,
    pub year: u16,
    pub fen: String,
    /// The game from here on.
    pub line: String,
    /// The moves of the game that answer to the plan.
    pub arrows: Vec<(u8, u8)>,
    /// The other colour has the plan.
    pub reversed: bool,
    pub mirrored: bool,
    pub diff: u32,
    pub matched: usize,
}

#[derive(Serialize)]
pub struct Similar {
    pub same: Vec<Match>,
    pub other: Vec<Match>,
    pub plan_moves: usize,
    /// Whether matches had to keep an isolated centre pawn.
    pub isolated: bool,
}

/// Seen with the side that has the plan moving up the board, optionally with the wings mirrored.
fn turn(mut bb: u64, colour: bool, wing: bool) -> u64 {
    if colour {
        bb = bb.swap_bytes();
    }
    if wing {
        bb = bb.reverse_bits().swap_bytes();
    }
    bb
}

fn square(s: u8, colour: bool, wing: bool) -> u8 {
    s ^ if colour { 56 } else { 0 } ^ if wing { 7 } else { 0 }
}

/// What a move means for matching: a pawn push to a square, a rook to a file, a piece to a square.
fn token(m: Move, colour: bool, wing: bool) -> Option<(Role, u8)> {
    let Move::Normal { role, from, to, capture, .. } = m else { return None };
    let (from, to) = (square(from as u8, colour, wing), square(to as u8, colour, wing));
    match role {
        Role::Pawn => capture.is_none().then_some((role, to)),
        Role::Rook => (from % 8 != to % 8).then_some((role, to % 8)),
        Role::King => None,
        _ => Some((role, to)),
    }
}

/// Whether there is a d-pawn, or an e-pawn, with no neighbour.
fn isolated(pawns: u64) -> [bool; 2] {
    let file = |f: u32| pawns & (0x0101_0101_0101_0101u64 << f) != 0;
    [file(3) && !file(2) && !file(4), file(4) && !file(3) && !file(5)]
}

struct Feat {
    own: u64,
    opp: u64,
    material: [[i32; 4]; 2],
}

fn features(pos: &Chess) -> Feat {
    let (b, me) = (pos.board(), pos.turn());
    let pawns = |c: Color| (b.pawns() & b.by_color(c)).0;
    let count = |c: Color| [Role::Knight, Role::Bishop, Role::Rook, Role::Queen].map(|r| b.by_piece(r.of(c)).count() as i32);
    Feat { own: pawns(me), opp: pawns(!me), material: [count(me), count(!me)] }
}

struct Hit {
    game: u32,
    ply: usize,
    colour: bool,
    wing: bool,
    diff: u32,
    matched: usize,
    score: f64,
}

/// `plan` is what should follow from `pos`: the mover's moves at the even places, replies between.
pub fn find(store: &Store, pos: &Chess, plan: &[Move]) -> Similar {
    let want = features(pos);
    let black = pos.turn() == Color::Black;
    let mine: Vec<(Role, u8)> = plan.iter().step_by(2).filter_map(|&m| token(m, black, false)).collect();
    let need = if mine.len() > 1 { mine.len() - 1 } else { mine.len() };
    // the query, seen with its mover at the bottom
    let (own, opp) = (turn(want.own, black, false), turn(want.opp, black, false));
    let keep = [isolated(own), isolated(opp)];
    let ids: Vec<u32> = (0..store.len() as u32)
        .into_par_iter()
        .filter(|&i| {
            let r = store.record(i);
            r.white_elo >= MIN_ELO && r.black_elo >= MIN_ELO && r.plies >= 20
        })
        .collect();
    let hits: Vec<Hit> = ids
        .par_iter()
        .flat_map_iter(|&id| {
            let mut p = store.start(id);
            let (mut states, mut played) = (vec![p.clone()], Vec::<Move>::new());
            for raw in store.moves(id).into_iter().take(80) {
                let Some(m) = cbh::to_move(&p, raw) else { break };
                p.play_unchecked(m);
                played.push(m);
                states.push(p.clone());
            }
            // the best position of this game, for the same side and for the reversed ones
            let mut best: [Option<Hit>; 2] = [None, None];
            for ply in 14..played.len().min(60) {
                let p = &states[ply];
                let colour = p.turn() == Color::Black;
                let f = features(p);
                for wing in [false, true] {
                    let (o, e) = (turn(f.own, colour, wing), turn(f.opp, colour, wing));
                    let diff = (o ^ own).count_ones() + (e ^ opp).count_ones();
                    if diff > MAX_DIFF {
                        continue;
                    }
                    let got = [isolated(o), isolated(e)];
                    if (0..2).any(|side| (0..2).any(|file| keep[side][file] && !got[side][file])) {
                        continue;
                    }
                    let next: Vec<(Role, u8)> = played[ply..].iter().take(AHEAD).step_by(2).filter_map(|&m| token(m, colour, wing)).collect();
                    let matched = mine.iter().filter(|t| next.contains(t)).count();
                    if matched < need {
                        continue;
                    }
                    let material: i32 = (0..2).map(|s| (0..4).map(|k| (f.material[s][k] - want.material[s][k]).abs()).sum::<i32>()).sum();
                    let score = 2.0 * matched as f64 - diff as f64 - 0.7 * material as f64;
                    let list = usize::from(colour != black || wing);
                    if best[list].as_ref().is_none_or(|h| score > h.score) {
                        best[list] = Some(Hit { game: id, ply, colour, wing, diff, matched, score });
                    }
                }
            }
            best.into_iter().flatten()
        })
        .collect();
    let rating = |g: u32| {
        let r = store.record(g);
        r.white_elo as u32 + r.black_elo as u32
    };
    let mut lists: [Vec<Hit>; 2] = Default::default();
    for h in hits {
        lists[usize::from(h.colour != black || h.wing)].push(h);
    }
    let [same, other] = lists.map(|mut list| {
        list.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| rating(b.game).cmp(&rating(a.game))).then(a.game.cmp(&b.game)));
        let mut pairs = HashSet::new();
        list.iter()
            .filter(|h| {
                let r = store.record(h.game);
                pairs.insert((r.white.min(r.black), r.white.max(r.black)))
            })
            .take(SHOWN)
            .map(|h| show(store, h, black, &mine))
            .collect()
    });
    Similar { same, other, plan_moves: mine.len(), isolated: keep != [[false; 2]; 2] }
}

fn show(store: &Store, h: &Hit, black: bool, mine: &[(Role, u8)]) -> Match {
    let r = store.record(h.game);
    let mut p = store.start(h.game);
    let (mut fen, mut line, mut arrows) = (String::new(), Vec::new(), Vec::new());
    for (i, raw) in store.moves(h.game).into_iter().take(h.ply + AHEAD).enumerate() {
        if i == h.ply {
            fen = Fen::from_position(&p, EnPassantMode::Legal).to_string();
        }
        let Some(m) = cbh::to_move(&p, raw) else { break };
        if i < h.ply {
            p.play_unchecked(m);
            continue;
        }
        if (i - h.ply) % 2 == 0 && token(m, h.colour, h.wing).is_some_and(|t| mine.contains(&t)) {
            if let Some(from) = m.from() {
                arrows.push((from as u8, m.to() as u8));
            }
        }
        let number = if p.turn().is_white() { format!("{}.", p.fullmoves()) } else if i == h.ply { format!("{}...", p.fullmoves()) } else { String::new() };
        line.push(format!("{number}{}", SanPlus::from_move_and_play_unchecked(&mut p, m)));
    }
    Match {
        id: h.game,
        ply: h.ply,
        white: store.player(r.white),
        black: store.player(r.black),
        white_elo: r.white_elo,
        black_elo: r.black_elo,
        year: r.year,
        fen,
        line: line.join(" "),
        arrows,
        reversed: h.colour != black,
        mirrored: h.wing,
        diff: h.diff,
        matched: h.matched,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirroring_maps_the_wings_and_colours() {
        // b2 seen with colours swapped is b7, with the wings mirrored g2
        assert_eq!(turn(1 << 9, true, false), 1 << 49);
        assert_eq!(turn(1 << 9, false, true), 1 << 14);
        assert_eq!(square(9, true, true), 54);
    }

    #[test]
    fn isolated_centre_pawns_are_found() {
        assert_eq!(isolated(1 << 27 | 1 << 9), [true, false]); // d4 with b2
        assert_eq!(isolated(1 << 27 | 1 << 18), [false, false]); // d4 with c3
    }
}
