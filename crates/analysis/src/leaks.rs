//! Repeated opening mistakes in one player's games.

use crate::cache::Cache;
use crate::pgn::PgnGame;
use crate::review::{line_text, score_of, win_of};
use anyhow::Result;
use serde::Serialize;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color, Move, Position};
use std::collections::HashMap;
use std::path::Path;

pub const DEPTH: u32 = 14;
/// Half-moves from the start that count as the opening.
const PLIES: usize = 24;
const MIN_TIMES: u32 = 3;
/// Points of winning chance a move must lose.
const MIN_LOSS: f64 = 5.0;
/// Positions already worse than this are not interesting.
const MIN_BEFORE: f64 = 20.0;

#[derive(Serialize)]
pub struct Leak {
    pub white: bool,
    /// SAN moves leading to the position.
    pub path: Vec<String>,
    pub played: String,
    pub better: String,
    pub played_squares: (u8, u8),
    pub better_squares: (u8, u8),
    pub times: u32,
    /// Your score in the games where you played it, percent.
    pub score: f64,
    pub win_before: f64,
    pub win_after: f64,
    /// Expected points lost over all the times it was played.
    pub cost: f64,
    pub punishment: String,
    pub instead: String,
}

struct Seen {
    pos: Chess,
    mv: Move,
    path: Vec<String>,
    times: u32,
    score: f64,
}

/// The moves `name` played at least `MIN_TIMES`, with how often and how they scored.
fn repeated(games: &[PgnGame], name: &str) -> Vec<Seen> {
    let mut seen: HashMap<(u64, String), Seen> = HashMap::new();
    let mut order = Vec::new();
    for g in games {
        let color = if g.tag("White").eq_ignore_ascii_case(name) {
            Color::White
        } else if g.tag("Black").eq_ignore_ascii_case(name) {
            Color::Black
        } else {
            continue;
        };
        let score = match (g.tag("Result"), color) {
            ("1/2-1/2", _) => 0.5,
            ("1-0", Color::White) | ("0-1", Color::Black) => 1.0,
            ("1-0", Color::Black) | ("0-1", Color::White) => 0.0,
            _ => continue,
        };
        if g.start != Chess::default() {
            continue;
        }
        let mut pos = g.start.clone();
        let mut path = Vec::new();
        for &m in g.moves.iter().take(PLIES) {
            if pos.turn() == color {
                let key = (store::position_hash(&pos), m.to_uci(CastlingMode::Standard).to_string());
                let entry = seen.entry(key.clone()).or_insert_with(|| {
                    order.push(key);
                    Seen { pos: pos.clone(), mv: m, path: path.clone(), times: 0, score: 0.0 }
                });
                entry.times += 1;
                entry.score += score;
            }
            path.push(SanPlus::from_move_and_play_unchecked(&mut pos, m).to_string());
        }
    }
    order.into_iter().filter_map(|k| seen.remove(&k)).filter(|s| s.times >= MIN_TIMES).collect()
}

fn squares(m: Move) -> (u8, u8) {
    match m.to_uci(CastlingMode::Standard) {
        UciMove::Normal { from, to, .. } => (from as u8, to as u8),
        _ => (0, 0),
    }
}

/// Costliest first.
pub fn find(
    games: &[PgnGame],
    name: &str,
    engine_path: &Path,
    cache: &Cache,
    workers: usize,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<Vec<Leak>> {
    let candidates = repeated(games, name);
    let mut positions = Vec::with_capacity(candidates.len() * 2);
    for c in &candidates {
        let mut after = c.pos.clone();
        after.play_unchecked(c.mv);
        positions.push(c.pos.clone());
        positions.push(after);
    }
    let lines = cache.analyze(engine_path, &positions, DEPTH, 1, workers, progress)?;
    let mut leaks = Vec::new();
    for (i, c) in candidates.iter().enumerate() {
        let (before, after) = (&lines[2 * i], &lines[2 * i + 1]);
        let after_pos = &positions[2 * i + 1];
        let win_before = win_of(score_of(&c.pos, before));
        let win_after = if after_pos.is_checkmate() { 100.0 } else { win_of(score_of(after_pos, after).negate()) };
        let Some(better) = before.first().and_then(|a| a.pv.first()).and_then(|u| UciMove::from_ascii(u.as_bytes()).ok()?.to_move(&c.pos).ok()) else {
            continue;
        };
        let loss = win_before - win_after;
        if loss < MIN_LOSS || win_before < MIN_BEFORE || better == c.mv {
            continue;
        }
        leaks.push(Leak {
            white: c.pos.turn().is_white(),
            path: c.path.clone(),
            played: SanPlus::from_move(c.pos.clone(), c.mv).to_string(),
            better: SanPlus::from_move(c.pos.clone(), better).to_string(),
            played_squares: squares(c.mv),
            better_squares: squares(better),
            times: c.times,
            score: (100.0 * c.score / c.times as f64).round(),
            win_before: win_before.round(),
            win_after: win_after.round(),
            cost: (c.times as f64 * loss / 10.0).round() / 10.0,
            punishment: after.first().map(|a| line_text(after_pos, &a.pv, 6)).unwrap_or_default(),
            instead: before.first().map(|a| line_text(&c.pos, &a.pv, 6)).unwrap_or_default(),
        });
    }
    leaks.sort_by(|a, b| b.cost.total_cmp(&a.cost));
    Ok(leaks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_the_named_players_repeats() {
        let one = "[White \"me\"]\n[Black \"x\"]\n[Result \"0-1\"]\n\n1. f3 e5 0-1\n\n";
        let games = crate::pgn::parse(&one.repeat(3));
        let found = repeated(&games, "ME");
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].times, found[0].score), (3, 0.0));
        assert!(repeated(&games, "nobody").is_empty());
    }
}
