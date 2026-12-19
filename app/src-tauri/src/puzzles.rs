//! The tactics trainer: serving puzzles and mining new ones in the background.

use crate::{engine_path, reply, workers, walk, AppState, PositionView, Reply};
use analysis::lichess::LichessDb;
use analysis::pgn;
use analysis::puzzles::{mine, Games, Params, PgnGames, Puzzle, PuzzleDb, StoreGames};
use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Position};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

fn db(state: &AppState) -> Result<PuzzleDb> {
    PuzzleDb::open(&state.data.join("puzzles.db"))
}

#[derive(Serialize)]
pub struct PuzzleView {
    id: i64,
    fen: String,
    /// The line in UCI: the solver's moves at the even places, the replies between.
    solution: Vec<String>,
    /// The position before the opponent's last move and that move, empty in older puzzles.
    prev_fen: String,
    prev: String,
    prev_san: String,
    /// The same line in SAN.
    san: Vec<String>,
    themes: Vec<String>,
    rating: u32,
    source: String,
    turn: &'static str,
}

fn view(p: Puzzle) -> Result<PuzzleView> {
    let mut pos: Chess = Fen::from_ascii(p.fen.as_bytes())?.into_position(CastlingMode::Standard)?;
    let turn = if pos.turn().is_white() { "white" } else { "black" };
    let mut san = Vec::new();
    for u in &p.solution {
        let m = UciMove::from_ascii(u.as_bytes())?.to_move(&pos)?;
        san.push(SanPlus::from_move_and_play_unchecked(&mut pos, m).to_string());
    }
    let prev_san = Fen::from_ascii(p.prev_fen.as_bytes())
        .ok()
        .and_then(|f| f.into_position::<Chess>(CastlingMode::Standard).ok())
        .and_then(|mut before| {
            let m = UciMove::from_ascii(p.prev.as_bytes()).ok()?.to_move(&before).ok()?;
            Some(SanPlus::from_move_and_play_unchecked(&mut before, m).to_string())
        })
        .unwrap_or_default();
    // older puzzles stored the whole engine line but only checked its first move
    let checked = if prev_san.is_empty() { 1 } else { p.solution.len() };
    let mut solution = p.solution;
    solution.truncate(checked);
    san.truncate(checked);
    Ok(PuzzleView { id: p.id, fen: p.fen, prev_fen: p.prev_fen, prev: p.prev, prev_san, solution, san, themes: p.themes, rating: p.rating, source: p.source, turn })
}

#[tauri::command(async)]
pub fn puzzle_next(state: State<AppState>, theme: Option<String>, exclude: Vec<i64>, lichess: Option<(u32, u32)>) -> Reply<Option<PuzzleView>> {
    reply((|| {
        let theme = theme.as_deref().filter(|t| !t.is_empty());
        let found = match lichess {
            // a rating range asks the Lichess puzzles
            Some((low, high)) => {
                let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos().wrapping_mul(2654435761));
                LichessDb::open(&crate::lichess::puzzle_file(&state))?.next(low, high, theme, &exclude, at)?
            }
            None => db(&state)?.next(theme, &exclude)?,
        };
        found.map(view).transpose()
    })())
}

#[derive(Serialize)]
pub struct Counts {
    ready: usize,
    solved: usize,
    /// Games loaded in My leaks, for the "my games" source.
    games: usize,
    /// Whether a game index is available for the database source.
    index: bool,
}

#[tauri::command(async)]
pub fn puzzle_counts(state: State<AppState>) -> Reply<Counts> {
    reply((|| {
        let (ready, solved) = db(&state)?.counts()?;
        let games = state.my_games.lock().unwrap().matches("[Event ").count();
        Ok(Counts { ready, solved, games, index: state.store().is_ok() })
    })())
}

#[tauri::command(async)]
pub fn puzzle_mark(state: State<AppState>, id: i64, solved: bool, source: String) -> Reply<()> {
    reply(if source == "lichess" {
        LichessDb::open(&crate::lichess::puzzle_file(&state)).and_then(|d| d.mark(id, solved))
    } else {
        db(&state).and_then(|d| d.mark(id, solved))
    })
}

/// Remembers the games loaded in My leaks, so puzzles can be mined from them.
#[tauri::command]
pub fn set_games(state: State<AppState>, text: String) {
    *state.my_games.lock().unwrap() = text;
}

#[tauri::command]
pub fn puzzle_stop(state: State<AppState>) {
    if let Some(stop) = state.mining.lock().unwrap().as_ref() {
        stop.store(true, Ordering::Relaxed);
    }
}

/// The position after playing `ucis` from `fen`, with the moves legal there.
#[tauri::command]
pub fn play_uci(fen: String, ucis: Vec<String>) -> Reply<PositionView> {
    reply((|| {
        let mut pos: Chess = Fen::from_ascii(fen.trim().as_bytes()).context("unreadable FEN")?.into_position(CastlingMode::Standard)?;
        let mut sans = Vec::new();
        for u in &ucis {
            let m = UciMove::from_ascii(u.as_bytes())?.to_move(&pos).map_err(|_| anyhow!("{u} is not legal there"))?;
            sans.push(SanPlus::from_move_and_play_unchecked(&mut pos, m).to_string());
        }
        walk(Some(&fen), &sans).map(|(_, v)| v)
    })())
}

#[derive(Serialize)]
pub struct Mined {
    found: u64,
    added: usize,
    secs: f64,
    positions: u64,
    stopped: bool,
}

/// Mines until `count` puzzles are found or Stop is pressed. Puzzles are saved as they come, so
/// the trainer can already serve them while this runs.
#[tauri::command(async)]
pub fn puzzle_mine(app: AppHandle, state: State<AppState>, source: String, mode: String, count: usize) -> Reply<Mined> {
    let stop = {
        let mut slot = state.mining.lock().unwrap();
        if slot.is_some() {
            return Err("puzzles are already being generated".into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        *slot = Some(stop.clone());
        stop
    };
    let result = (|| {
        let params = match mode.as_str() {
            "thorough" => Params::thorough(),
            _ => Params::fast(),
        };
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let store;
        let parsed;
        let games: Box<dyn Games> = if source == "mine" {
            let text = state.my_games.lock().unwrap().clone();
            parsed = pgn::parse(&text);
            if parsed.is_empty() {
                return Err(anyhow!("load your games in My leaks first (download them or choose a PGN file)"));
            }
            Box::new(PgnGames(&parsed))
        } else {
            store = state.store()?;
            Box::new(StoreGames::sample(&store, 2200, 3000, 200_000, seed))
        };
        let out = db(&state)?;
        let target = count.max(1);
        let stats = mine(&*games, &engine_path()?, &params, workers(), target, &stop, &out, &|s| {
            let _ = app.emit("progress", ("Mining puzzles", s.found as usize, target));
        })?;
        Ok(Mined { found: stats.found, added: stats.inserted, secs: stats.secs, positions: stats.positions, stopped: stop.load(Ordering::Relaxed) })
    })();
    *state.mining.lock().unwrap() = None;
    reply(result)
}
