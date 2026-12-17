//! Everything about one position: name, results, next moves and both sides' plans.

use crate::plans::{self, Plans, Sample};
use crate::structure::{self, Structures};
use anyhow::{anyhow, Result};
use serde::Serialize;
use shakmaty::san::{San, SanPlus};
use shakmaty::{Chess, Position};
use store::{Filter, Hit, Store};

/// Games mined for plans; percentages are then accurate to a few points.
pub const SAMPLE: usize = 1200;
/// Too few games to say what is usual.
pub const MIN_FOR_PLANS: usize = 20;

#[derive(Serialize)]
pub struct MoveRow {
    pub san: String,
    pub from: u8,
    pub to: u8,
    pub games: u64,
    /// white wins, draws, black wins
    pub results: [u64; 3],
}

#[derive(Serialize)]
pub struct Explored {
    pub name: String,
    pub games: u64,
    pub results: [u64; 3],
    pub moves: Vec<MoveRow>,
    pub plans: Option<Plans>,
}

/// Plays SAN moves from the start, returning the position.
pub fn play<S: AsRef<str>>(sans: &[S]) -> Result<Chess> {
    let mut pos = Chess::default();
    for san in sans {
        let san = san.as_ref();
        let m = San::from_ascii(san.trim_end_matches(['+', '#']).as_bytes())?
            .to_move(&pos)
            .map_err(|_| anyhow!("{san} is not legal there"))?;
        pos.play_unchecked(m);
    }
    Ok(pos)
}

/// Games grouped by pawn structure.
pub const STRUCTURE_SAMPLE: usize = 20_000;

/// The next moves of an evenly spaced subset of the games.
pub fn samples(store: &Store, pos: &Chess, hits: &[Hit], limit: usize) -> Vec<Sample> {
    // unfinished games say nothing about results, so they are left out
    let step = (hits.len() / limit.max(1)).max(1);
    hits.iter()
        .step_by(step)
        .filter(|hit| store.record(hit.game).result < 3)
        .take(limit)
        .map(|hit| {
            let mut p = pos.clone();
            let mut moves = Vec::with_capacity(plans::HORIZON);
            for raw in store.moves(hit.game).into_iter().skip(hit.ply as usize).take(plans::HORIZON) {
                let Some(m) = cbh::to_move(&p, raw) else { break };
                p.play_unchecked(m);
                moves.push(m);
            }
            Sample { moves, result: store.record(hit.game).result }
        })
        .collect()
}

pub fn structures(store: &Store, pos: &Chess, start_ply: usize, filter: &Filter) -> Structures {
    let stats = store.query(pos, filter);
    structure::group(pos, start_ply, &samples(store, pos, &stats.hits, STRUCTURE_SAMPLE))
}

/// `sans` is how the position was reached, used only for its name.
pub fn explore<S: AsRef<str>>(store: &Store, pos: &Chess, sans: &[S], filter: &Filter) -> Explored {
    let stats = store.query(pos, filter);
    let moves = stats
        .moves
        .iter()
        .filter_map(|s| {
            let m = cbh::to_move(pos, s.mv)?;
            let store::RawMove::Normal { from, to, .. } = s.mv else { return None };
            let [w, d, b, _] = s.results;
            Some(MoveRow { san: SanPlus::from_move(pos.clone(), m).to_string(), from, to, games: s.games(), results: [w, d, b] })
        })
        .collect();
    let plans = (stats.hits.len() >= MIN_FOR_PLANS).then(|| plans::mine(pos, &samples(store, pos, &stats.hits, SAMPLE)));
    let [w, d, b, _] = stats.results;
    Explored {
        name: crate::eco::name(sans).unwrap_or_else(|| {
            if *pos == Chess::default() { "Starting position" } else { "Unnamed position" }.into()
        }),
        games: stats.games,
        results: [w, d, b],
        moves,
        plans,
    }
}
