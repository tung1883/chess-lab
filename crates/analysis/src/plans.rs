//! Plans: a goal move plus the earlier moves of the same side needed to make it possible,
//! counted over the games that reached a position.

use serde::Serialize;
use shakmaty::{attacks, Board, Chess, Color, Move, Piece, Position, Role, Square};
use std::collections::{BTreeMap, HashMap};

/// How far ahead plans are looked for, in half-moves.
pub const HORIZON: usize = 24;
const MAX_STEPS: usize = 4;
/// A plan must appear in this share of games.
const MIN_SHARE: f64 = 0.10;
/// A shorter plan is hidden when this share of its games carry on into a longer one.
const ABSORB: f64 = 0.6;
const SHOWN: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Step {
    role: u8,
    pub from: u8,
    pub to: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlanStep {
    pub from: u8,
    pub to: u8,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Plan {
    pub steps: Vec<PlanStep>,
    /// Share of games, percent.
    pub pct: u8,
    /// White's score in those games, percent.
    pub white_score: f32,
    /// Median move number at which the plan is complete.
    pub done_by: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Plans {
    pub white: Vec<Plan>,
    pub black: Vec<Plan>,
    pub games: usize,
}

/// One game from the position on: its next moves and result (0 white, 1 draw, 2 black).
pub struct Sample {
    pub moves: Vec<Move>,
    pub result: u8,
}

fn role_of(code: u8) -> Role {
    [Role::Pawn, Role::Knight, Role::Bishop, Role::Rook, Role::Queen, Role::King][code as usize - 1]
}

/// Can this chain be played on the start position with the other side standing still?
fn playable(start: &Board, chain: &[Step], color: Color) -> bool {
    let mut board = start.clone();
    for step in chain {
        let (from, to, role) = (Square::new(step.from as u32), Square::new(step.to as u32), role_of(step.role));
        if board.piece_at(from) != Some(Piece { color, role }) || board.color_at(to) == Some(color) {
            return false;
        }
        let occupied = board.occupied();
        let ok = if role == Role::Pawn {
            // pawn captures are never part of a plan, so only pushes remain
            let dir: i32 = if color.is_white() { 8 } else { -8 };
            let (f, t) = (step.from as i32, step.to as i32);
            let start_rank = if color.is_white() { 1 } else { 6 };
            !occupied.contains(to)
                && (t == f + dir
                    || (t == f + 2 * dir && f / 8 == start_rank && !occupied.contains(Square::new((f + dir) as u32))))
        } else {
            attacks::attacks(from, Piece { color, role }, occupied).contains(to)
        };
        if !ok {
            return false;
        }
        board.discard_piece_at(from);
        board.set_piece_at(to, Piece { color, role });
    }
    true
}

struct Event {
    step: Step,
    needs: Vec<usize>,
}

/// The chains one game played, with the move number that completed each.
fn chains(start: &Chess, sample: &Sample, memo: &mut HashMap<(bool, Vec<Step>), bool>) -> [BTreeMap<Vec<Step>, u32>; 2] {
    let mut pos = start.clone();
    let mut events: [Vec<Event>; 2] = [Vec::new(), Vec::new()];
    let mut got: [BTreeMap<Vec<Step>, u32>; 2] = Default::default();
    for &m in sample.moves.iter().take(HORIZON) {
        let side = pos.turn();
        let s = usize::from(!side.is_white());
        let move_number = pos.fullmoves().get();
        if let Move::Normal { role, from, to, capture, .. } = m {
            let pawn_capture = role == Role::Pawn && capture.is_some();
            if role != Role::King && !pawn_capture {
                let step = Step { role: role as u8, from: from as u8, to: to as u8 };
                let list = &events[s];
                let mut needs: Vec<usize> = Vec::new();
                // the move that brought this piece here
                if let Some(j) = list.iter().rposition(|e| e.step.to == step.from && e.step.role == step.role) {
                    needs.extend(&list[j].needs);
                    needs.push(j);
                }
                // the moves that cleared the path and the target
                for q in attacks::between(from, to).into_iter().chain([to]) {
                    if let Some(j) = list.iter().rposition(|e| e.step.from == q as u8) {
                        needs.extend(&list[j].needs);
                        needs.push(j);
                    }
                }
                needs.sort_unstable();
                needs.dedup();
                if needs.len() < MAX_STEPS {
                    let chain: Vec<Step> = needs.iter().map(|&j| list[j].step).chain([step]).collect();
                    let ok = *memo.entry((side.is_white(), chain.clone())).or_insert_with(|| playable(start.board(), &chain, side));
                    if ok {
                        got[s].entry(chain).or_insert(move_number);
                    }
                }
                events[s].push(Event { step, needs });
            }
        }
        if !pos.is_legal(m) {
            break;
        }
        pos.play_unchecked(m);
    }
    got
}

#[derive(Default)]
struct Count {
    games: u32,
    score: f64,
    decided: u32,
    moves: Vec<u32>,
}

fn label(step: Step) -> String {
    let to = Square::new(step.to as u32);
    match role_of(step.role) {
        Role::Pawn => to.to_string(),
        role => format!("{}{to}", role.upper_char()),
    }
}

fn pick(counts: HashMap<Vec<Step>, Count>, total: usize) -> Vec<Plan> {
    let common: Vec<(Vec<Step>, Count)> = counts.into_iter().filter(|(_, c)| c.games as f64 >= total as f64 * MIN_SHARE).collect();
    let absorbed = |k: &[Step], c: &Count| {
        common.iter().any(|(o, w)| o.len() > k.len() && k.iter().all(|s| o.contains(s)) && o.iter().any(|s| !k.contains(s)) && w.games as f64 >= ABSORB * c.games as f64)
    };
    let mut keep: Vec<usize> = (0..common.len()).filter(|&i| !absorbed(&common[i].0, &common[i].1)).collect();
    keep.sort_by(|&a, &b| common[b].1.games.cmp(&common[a].1.games).then_with(|| common[a].0.cmp(&common[b].0)));
    keep.into_iter()
        .take(SHOWN)
        .map(|i| {
            let (chain, c) = &common[i];
            let mut moves = c.moves.clone();
            moves.sort_unstable();
            Plan {
                steps: chain.iter().map(|&s| PlanStep { from: s.from, to: s.to, text: label(s) }).collect(),
                pct: (100.0 * c.games as f64 / total as f64).round() as u8,
                white_score: (1000.0 * c.score / c.decided.max(1) as f64).round() as f32 / 10.0,
                done_by: moves[(moves.len() - 1) / 2],
            }
        })
        .collect()
}

pub fn mine(start: &Chess, samples: &[Sample]) -> Plans {
    let mut counts: [HashMap<Vec<Step>, Count>; 2] = Default::default();
    let mut memo = HashMap::new();
    for sample in samples {
        for (s, found) in chains(start, sample, &mut memo).into_iter().enumerate() {
            for (chain, move_number) in found {
                let c = counts[s].entry(chain).or_default();
                c.games += 1;
                if sample.result < 3 {
                    c.decided += 1;
                    c.score += [1.0, 0.5, 0.0][sample.result as usize];
                }
                c.moves.push(move_number);
            }
        }
    }
    let [white, black] = counts;
    Plans { white: pick(white, samples.len()), black: pick(black, samples.len()), games: samples.len() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shakmaty::san::San;

    fn game(sans: &str) -> Sample {
        let mut pos = Chess::default();
        let moves = sans
            .split(' ')
            .map(|s| {
                let m = San::from_ascii(s.as_bytes()).unwrap().to_move(&pos).unwrap();
                pos.play_unchecked(m);
                m
            })
            .collect();
        Sample { moves, result: 0 }
    }

    fn texts(plans: &[Plan]) -> Vec<String> {
        plans.iter().map(|p| p.steps.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ")).collect()
    }

    #[test]
    fn a_later_move_carries_its_prerequisites() {
        // Bc4 needs e4 first, and both games play it
        let games = [game("e4 e5 Bc4 Nc6"), game("e4 e5 Bc4 Nf6")];
        let plans = mine(&Chess::default(), &games);
        assert_eq!(texts(&plans.white), ["e4 Bc4"]);
        assert_eq!(plans.white[0].pct, 100);
    }

    #[test]
    fn unrelated_moves_stay_apart() {
        let plans = mine(&Chess::default(), &[game("e4 e5 a3 a6")]);
        let mut white = texts(&plans.white);
        white.sort();
        assert_eq!(white, ["a3", "e4"]);
    }
}
