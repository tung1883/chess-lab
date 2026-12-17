//! Game review. Judgements and accuracy follow Lichess (lila `Advice.scala`,
//! `AccuracyPercent.scala`), rewritten from the published formulas; Book, Forced and Great are
//! this app's own.

use crate::cache::Cache;
use anyhow::Result;
use engine::{Analysis, Score};
use serde::Serialize;
use shakmaty::san::{San, SanPlus};
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color, Move, Position, Role};
use std::collections::BTreeMap;
use std::path::Path;
use store::{Filter, Store};

pub const DEPTH: u32 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Class { Book, Forced, Great, Best, Good, Inaccuracy, Mistake, Blunder }

#[derive(Serialize)]
pub struct ReviewPly {
    pub san: String,
    pub from: u8,
    pub to: u8,
    pub class: Class,
    pub accuracy: f64,
    pub notes: Vec<String>,
    pub database: Option<String>,
    /// The engine's choice, when it differs.
    pub best: Option<(u8, u8)>,
}

#[derive(Serialize)]
pub struct Evaluation {
    pub fen: String,
    /// White's winning chances, percent.
    pub win: f64,
    pub label: String,
}

#[derive(Serialize)]
pub struct Review {
    pub plies: Vec<ReviewPly>,
    /// One more than `plies`: the position before each move and after the last.
    pub positions: Vec<Evaluation>,
    pub white_accuracy: f64,
    pub black_accuracy: f64,
    pub white_counts: BTreeMap<Class, u32>,
    pub black_counts: BTreeMap<Class, u32>,
}

/// Win percentage of an evaluation in centipawns, capped at ±10 pawns.
pub fn win(cp: i32) -> f64 {
    100.0 / (1.0 + (-0.00368208 * cp.clamp(-1000, 1000) as f64).exp())
}

pub fn win_of(score: Score) -> f64 {
    match score {
        Score::Cp(c) => win(c),
        Score::Mate(m) => win(if m > 0 { 1000 } else { -1000 }),
    }
}

pub fn move_accuracy(before: f64, after: f64) -> f64 {
    if after >= before {
        return 100.0;
    }
    (103.1668100711649 * (-0.04354415386753951 * (before - after)).exp() - 3.166924740191411 + 1.0).clamp(0.0, 100.0)
}

/// Both scores from the mover's point of view.
pub fn judge(before: Score, after: Score) -> Option<Class> {
    use Class::*;
    match (before, after) {
        (Score::Cp(a), Score::Cp(b)) => {
            let delta = (win(a) - win(b)) / 50.0; // change in winning chances, -1..1
            [(0.3, Blunder), (0.2, Mistake), (0.1, Inaccuracy)].into_iter().find(|&(t, _)| delta >= t - 1e-9).map(|(_, c)| c)
        }
        // a mate against the mover appears
        (Score::Cp(a), Score::Mate(n)) if n <= 0 => Some(if a < -999 { Inaccuracy } else if a < -700 { Mistake } else { Blunder }),
        // a forced mate is thrown away
        (Score::Mate(p), Score::Cp(b)) if p > 0 => Some(if b > 999 { Inaccuracy } else if b > 700 { Mistake } else { Blunder }),
        (Score::Mate(p), Score::Mate(n)) if p > 0 && n <= 0 => Some(Blunder),
        _ => None,
    }
}

/// Lichess game accuracy: the mean of a volatility-weighted mean and a harmonic mean.
/// `white_win` holds White's winning chances for every position of the game.
pub fn game_accuracy(white_win: &[f64], first: Color) -> (f64, f64) {
    if white_win.len() < 2 {
        return (100.0, 100.0);
    }
    let size = ((white_win.len() - 1) / 10).clamp(2, 8).min(white_win.len());
    let deviation = |w: &[f64]| {
        let mean = w.iter().sum::<f64>() / w.len() as f64;
        (w.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / w.len() as f64).sqrt().clamp(0.5, 12.0)
    };
    let weights: Vec<f64> = std::iter::repeat_n(&white_win[..size], size.saturating_sub(2))
        .chain(white_win.windows(size))
        .map(deviation)
        .collect();
    let side = |color: Color| {
        let (mut sum, mut total, mut inverse, mut n) = (0.0, 0.0, 0.0, 0u32);
        for (i, pair) in white_win.windows(2).enumerate() {
            if (i % 2 == 0) != (first == color) {
                continue;
            }
            let (b, a) = if color.is_white() { (pair[0], pair[1]) } else { (100.0 - pair[0], 100.0 - pair[1]) };
            let acc = move_accuracy(b, a);
            let weight = weights.get(i).copied().unwrap_or(0.5);
            sum += acc * weight;
            total += weight;
            inverse += 1.0 / acc.max(1.0);
            n += 1;
        }
        if n == 0 {
            return 100.0;
        }
        ((sum / total + n as f64 / inverse) / 2.0 * 10.0).round() / 10.0
    };
    (side(Color::White), side(Color::Black))
}

fn value(role: Role) -> u32 {
    match role {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        Role::King => 99,
    }
}

fn material(pos: &Chess, side: Color) -> i32 {
    pos.board().occupied().into_iter().filter_map(|s| pos.board().piece_at(s)).filter(|p| p.role != Role::King).map(|p| {
        let v = value(p.role) as i32;
        if p.color == side { v } else { -v }
    }).sum()
}

/// Moves anyone would find, which therefore do not deserve "Great".
pub fn obvious(pos: &Chess, m: Move) -> bool {
    let Move::Normal { role, from, to, capture, .. } = m else { return true };
    if pos.is_check() {
        return true;
    }
    let board = pos.board();
    let occupied = board.occupied();
    let them = !pos.turn();
    // rescuing a threatened piece
    let attackers = board.attacks_to(from, them, occupied);
    if attackers.any()
        && (board.attacks_to(from, pos.turn(), occupied).is_empty()
            || attackers.into_iter().filter_map(|s| board.role_at(s)).any(|a| value(a) < value(role)))
    {
        return true;
    }
    // taking free material
    capture.is_some_and(|c| value(c) > value(role) || board.attacks_to(to, them, occupied).is_empty())
}

fn best_move(pos: &Chess, lines: &[Analysis]) -> Option<Move> {
    lines.first()?.pv.first().and_then(|u| UciMove::from_ascii(u.as_bytes()).ok()?.to_move(pos).ok())
}

/// The first moves of an engine line, as "12.Nf3 Nc6 13.d4".
pub fn line_text(pos: &Chess, pv: &[String], limit: usize) -> String {
    let mut pos = pos.clone();
    let mut out: Vec<String> = Vec::new();
    for uci in pv.iter().take(limit) {
        let Some(m) = UciMove::from_ascii(uci.as_bytes()).ok().and_then(|u| u.to_move(&pos).ok()) else { break };
        let number = if pos.turn().is_white() {
            format!("{}.", pos.fullmoves())
        } else if out.is_empty() {
            format!("{}...", pos.fullmoves())
        } else {
            String::new()
        };
        out.push(format!("{number}{}", SanPlus::from_move_and_play_unchecked(&mut pos, m)));
    }
    out.join(" ")
}

/// The score of a position for the side to move, also for finished games.
pub fn score_of(pos: &Chess, lines: &[Analysis]) -> Score {
    match lines.first() {
        Some(a) => a.score,
        None if pos.is_checkmate() => Score::Mate(0),
        None => Score::Cp(0),
    }
}

/// Judges a game given the engine's lines for every position (`positions.len() == moves.len() + 1`).
pub fn assess(positions: &[Chess], moves: &[Move], lines: &[Vec<Analysis>], store: Option<&Store>) -> Review {
    let mut plies = Vec::with_capacity(moves.len());
    let mut in_book = store.is_some();
    let mut previous: Option<Move> = None;
    for (i, &m) in moves.iter().enumerate() {
        let pos = &positions[i];
        let before = score_of(pos, &lines[i]);
        let delivered = positions[i + 1].is_checkmate();
        let after = if delivered { Score::Mate(1) } else { score_of(&positions[i + 1], &lines[i + 1]).negate() };
        let best = best_move(pos, &lines[i]);
        let is_best = best == Some(m);
        let (before_win, after_win) = (win_of(before), if delivered { 100.0 } else { win_of(after) });
        let verdict = if is_best || delivered { None } else { judge(before, after) };
        let second = lines[i].get(1).map(|a| win_of(a.score));
        let recapture = previous.is_some_and(|p| p.is_capture() && m.is_capture() && p.to() == m.to());
        let mut class = verdict.unwrap_or(match second {
            Some(s) if is_best && before_win - s >= 10.0 && !recapture && !obvious(pos, m) => Class::Great,
            _ if is_best => Class::Best,
            _ => Class::Good,
        });
        let san = SanPlus::from_move(pos.clone(), m).to_string();

        let mut database = None;
        if in_book {
            let stats = store.expect("in_book implies a store").query(pos, &Filter { min_elo: 2200, ..Default::default() });
            let games_of = |x: &store::MoveStat| cbh::to_move(pos, x.mv);
            let total: u64 = stats.moves.iter().map(|x| x.games()).sum();
            if total >= 20 {
                let played = stats.moves.iter().find(|x| games_of(x) == Some(m)).map_or(0, |x| x.games());
                let share = 100.0 * played as f64 / total as f64;
                let mut note = format!("Database: {san} was played in {share:.0}% of {total} games here");
                match stats.moves.first().and_then(games_of) {
                    Some(top) if top != m => {
                        let top_share = 100.0 * stats.moves[0].games() as f64 / total as f64;
                        note += &format!("; the usual move is {} ({top_share:.0}%).", SanPlus::from_move(pos.clone(), top));
                    }
                    _ => note.push('.'),
                }
                if share < 5.0 {
                    note += " You left the common path.";
                    in_book = false;
                } else if total >= 100 && verdict.is_none() {
                    class = Class::Book;
                }
                database = Some(note);
            } else {
                in_book = false;
            }
        }
        if pos.legal_moves().len() == 1 {
            class = Class::Forced;
        }

        let mut notes = Vec::new();
        match class {
            Class::Inaccuracy | Class::Mistake | Class::Blunder => {
                notes.push(format!("Winning chances fall from {before_win:.0}% to {after_win:.0}%."));
                if let Some(b) = best {
                    notes.push(format!("Better was {}: {}.", San::from_move(pos, b), line_text(pos, &lines[i][0].pv, 5)));
                }
                if let Some(reply) = lines[i + 1].first() {
                    notes.push(format!("Engine reply: {}.", line_text(&positions[i + 1], &reply.pv, 5)));
                    let mut end = positions[i + 1].clone();
                    for u in reply.pv.iter().take(6) {
                        let Some(r) = UciMove::from_ascii(u.as_bytes()).ok().and_then(|u| u.to_move(&end).ok()) else { break };
                        end.play_unchecked(r);
                    }
                    let lost = material(pos, pos.turn()) - material(&end, pos.turn());
                    if lost >= 2 {
                        notes.push(format!("That line leaves the mover about {lost} points of material down."));
                    }
                }
                if let (Score::Mate(n), false) = (before, matches!(after, Score::Mate(x) if x > 0)) {
                    if n > 0 {
                        notes.push(format!("A forced mate in {n} was missed."));
                    }
                }
            }
            Class::Great => notes.push(format!(
                "The only move that holds the evaluation: the next best gives {:.0}% against {before_win:.0}%.",
                second.unwrap_or_default()
            )),
            _ => {}
        }
        let squares = |m: Move| match m.to_uci(CastlingMode::Standard) {
            UciMove::Normal { from, to, .. } => (from as u8, to as u8),
            _ => (0, 0),
        };
        let (from, to) = squares(m);
        plies.push(ReviewPly {
            san,
            from,
            to,
            class,
            accuracy: (move_accuracy(before_win, if is_best { before_win } else { after_win }) * 10.0).round() / 10.0,
            notes,
            database,
            best: best.filter(|_| !is_best).map(squares),
        });
        previous = Some(m);
    }

    let evaluations: Vec<Evaluation> = positions
        .iter()
        .zip(lines)
        .map(|(p, l)| {
            let score = score_of(p, l);
            let white = if p.turn().is_white() { score } else { score.negate() };
            let label = match white {
                _ if p.is_checkmate() => if p.turn().is_white() { "0-1".into() } else { "1-0".into() },
                Score::Mate(n) => format!("#{n:+}"),
                Score::Cp(c) => format!("{:+.1}", c as f64 / 100.0),
            };
            let win = if p.is_checkmate() { if p.turn().is_white() { 0.0 } else { 100.0 } } else { win_of(white) };
            Evaluation { fen: shakmaty::fen::Fen::from_position(p, shakmaty::EnPassantMode::Legal).to_string(), win, label }
        })
        .collect();
    let chances: Vec<f64> = evaluations.iter().map(|e| e.win).collect();
    let first = positions[0].turn();
    let (white_accuracy, black_accuracy) = game_accuracy(&chances, first);
    let mut white_counts = BTreeMap::new();
    let mut black_counts = BTreeMap::new();
    for (i, p) in plies.iter().enumerate() {
        let side = if (i % 2 == 0) == first.is_white() { &mut white_counts } else { &mut black_counts };
        *side.entry(p.class).or_insert(0) += 1;
    }
    Review { plies, positions: evaluations, white_accuracy, black_accuracy, white_counts, black_counts }
}

#[allow(clippy::too_many_arguments)]
pub fn review(
    start: &Chess,
    moves: &[Move],
    engine_path: &Path,
    cache: &Cache,
    store: Option<&Store>,
    depth: u32,
    workers: usize,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<Review> {
    let mut positions = vec![start.clone()];
    for &m in moves {
        let mut p = positions[positions.len() - 1].clone();
        p.play_unchecked(m);
        positions.push(p);
    }
    let lines = cache.analyze(engine_path, &positions, depth, 2, workers, progress)?;
    Ok(assess(&positions, moves, &lines, store))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds() {
        assert_eq!(judge(Score::Cp(0), Score::Cp(-40)), None);
        assert_eq!(judge(Score::Cp(0), Score::Cp(-60)), Some(Class::Inaccuracy));
        assert_eq!(judge(Score::Cp(0), Score::Cp(-120)), Some(Class::Mistake));
        assert_eq!(judge(Score::Cp(0), Score::Cp(-200)), Some(Class::Blunder));
        assert_eq!(judge(Score::Cp(-1200), Score::Mate(-4)), Some(Class::Inaccuracy));
        assert_eq!(judge(Score::Mate(3), Score::Cp(500)), Some(Class::Blunder));
        assert_eq!(judge(Score::Mate(3), Score::Mate(5)), None);
    }

    #[test]
    fn a_game_without_errors_scores_full_accuracy() {
        assert_eq!(game_accuracy(&[50.0; 21], Color::White), (100.0, 100.0));
        let (white, black) = game_accuracy(&[50.0, 20.0, 20.0, 20.0, 20.0], Color::White);
        assert!(white < 80.0 && black == 100.0, "{white} {black}");
    }
}
