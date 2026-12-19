//! Commands the interface calls. Slow ones run off the UI thread (`command(async)`).

mod database;
mod games;
mod lichess;
mod puzzles;

use analysis::cache::Cache;
use analysis::explore::{self, Explored};
use analysis::structure::Structures;
use analysis::{leaks, pgn, review};
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use shakmaty::fen::Fen;
use shakmaty::san::{San, SanPlus};
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use store::{Filter, Store};
use tauri::{AppHandle, Emitter, Manager, State};

/// Positions with more games than this are worth remembering.
const REMEMBER: u64 = 20_000;

#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    pub database: String,
    pub index: String,
}

/// The root of the system drive on Windows, where paths stay short; the home folder elsewhere.
fn default_index() -> String {
    match std::env::var_os("HOME") {
        Some(home) if !cfg!(windows) => PathBuf::from(home).join("chess-lab-index").display().to_string(),
        _ => r"C:\chess-lab-index".into(),
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            database: String::new(),
            index: default_index(),
        }
    }
}

#[derive(Default)]
struct AppState {
    settings: Mutex<Settings>,
    store: Mutex<Option<Arc<Store>>>,
    database: Mutex<Option<Arc<cbh::Database>>>,
    cache: Mutex<Option<Arc<Mutex<Cache>>>>,
    explored: Mutex<HashMap<(String, u16), Arc<Explored>>>,
    /// PGN text of the games loaded in My leaks, for mining puzzles from them.
    my_games: Mutex<String>,
    /// Set while puzzles are being mined; setting the flag stops the job.
    mining: Mutex<Option<Arc<AtomicBool>>>,
    data: PathBuf,
}

impl AppState {
    fn store(&self) -> Result<Arc<Store>> {
        let mut slot = self.store.lock().unwrap();
        if slot.is_none() {
            let dir = self.settings.lock().unwrap().index.clone();
            *slot = Some(Arc::new(Store::open(dir.as_ref())?));
        }
        Ok(slot.clone().unwrap())
    }

    fn cache(&self) -> Result<Arc<Mutex<Cache>>> {
        let mut slot = self.cache.lock().unwrap();
        if slot.is_none() {
            *slot = Some(Arc::new(Mutex::new(Cache::open(&self.data.join("engine-cache.db"))?)));
        }
        Ok(slot.clone().unwrap())
    }
}

type Reply<T> = Result<T, String>;

fn reply<T>(r: Result<T>) -> Reply<T> {
    r.map_err(|e| format!("{e:#}"))
}

fn engine_path() -> Result<PathBuf> {
    engine::find().ok_or_else(|| anyhow!("Stockfish was not found. Set STOCKFISH_PATH or put Stockfish on PATH."))
}

fn workers() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get() / 2).max(1)
}

#[derive(Serialize)]
struct Legal {
    from: u8,
    to: u8,
    san: String,
    promotion: Option<char>,
}

#[derive(Serialize)]
struct PositionView {
    fen: String,
    last: Option<(u8, u8)>,
    legal: Vec<Legal>,
    /// The moves in canonical SAN.
    line: Vec<String>,
}

/// From, to and promotion, with castling written as the king's two-square move.
fn squares(m: shakmaty::Move) -> (u8, u8, Option<char>) {
    match m.to_uci(CastlingMode::Standard) {
        UciMove::Normal { from, to, promotion } => (from as u8, to as u8, promotion.map(|r| r.char())),
        _ => (0, 0, None),
    }
}

/// Plays `sans` from `fen` (or the normal start).
fn walk(fen: Option<&str>, sans: &[String]) -> Result<(Chess, PositionView)> {
    let mut pos: Chess = match fen.map(str::trim).filter(|f| !f.is_empty()) {
        Some(f) => Fen::from_ascii(f.as_bytes())
            .context("unreadable FEN")?
            .into_position(CastlingMode::Standard)
            .map_err(|_| anyhow!("that position is not possible"))?,
        None => Chess::default(),
    };
    let (mut last, mut line) = (None, Vec::new());
    for san in sans {
        let m = San::from_ascii(san.trim_end_matches(['+', '#']).as_bytes())?.to_move(&pos).map_err(|_| anyhow!("{san} is not legal there"))?;
        let (from, to, _) = squares(m);
        last = Some((from, to));
        line.push(SanPlus::from_move_and_play_unchecked(&mut pos, m).to_string());
    }
    let legal = pos
        .legal_moves()
        .into_iter()
        .map(|m| {
            let (from, to, promotion) = squares(m);
            Legal { from, to, promotion, san: SanPlus::from_move(pos.clone(), m).to_string() }
        })
        .collect();
    let view = PositionView { fen: Fen::from_position(&pos, EnPassantMode::Legal).to_string(), last, legal, line };
    Ok((pos, view))
}

#[tauri::command]
fn position(fen: Option<String>, sans: Vec<String>) -> Reply<PositionView> {
    reply(walk(fen.as_deref(), &sans).map(|(_, v)| v))
}

#[tauri::command(async)]
fn explore_position(state: State<AppState>, fen: Option<String>, sans: Vec<String>, min_elo: u16) -> Reply<Arc<Explored>> {
    reply((|| {
        let (pos, view) = walk(fen.as_deref(), &sans)?;
        // the name depends on the move order, so it is part of the key
        let key = (format!("{} {}", view.fen, view.line.join(" ")), min_elo);
        if let Some(hit) = state.explored.lock().unwrap().get(&key) {
            return Ok(hit.clone());
        }
        let names: &[String] = if fen.is_none() { &view.line } else { &[] };
        let found = Arc::new(explore::explore(&*state.store()?, &pos, names, &Filter { min_elo, ..Default::default() }));
        if found.games > REMEMBER {
            state.explored.lock().unwrap().insert(key, found.clone());
        }
        Ok(found)
    })())
}

#[tauri::command(async)]
fn structures(state: State<AppState>, fen: Option<String>, sans: Vec<String>, min_elo: u16) -> Reply<Structures> {
    reply((|| {
        let (pos, view) = walk(fen.as_deref(), &sans)?;
        // a set-up position has no known move number, so count it from its FEN
        let played = if fen.is_none() { view.line.len() } else { (pos.fullmoves().get() as usize - 1) * 2 + usize::from(pos.turn().is_black()) + view.line.len() };
        Ok(explore::structures(&*state.store()?, &pos, played, &Filter { min_elo, ..Default::default() }))
    })())
}

#[tauri::command(async)]
fn evaluate(state: State<AppState>, fen: String) -> Reply<String> {
    reply((|| {
        let (pos, _) = walk(Some(&fen), &[])?;
        let lines = state.cache()?.lock().unwrap().analyze(&engine_path()?, std::slice::from_ref(&pos), 16, 1, 1, &|_, _| {})?;
        let score = review::score_of(&pos, &lines[0]);
        let white = if pos.turn().is_white() { score } else { score.negate() };
        Ok(match white {
            engine::Score::Cp(c) => format!("{:+.1}", c as f64 / 100.0),
            engine::Score::Mate(n) => format!("#{n:+}"),
        })
    })())
}

#[derive(Serialize)]
struct GameReview {
    white: String,
    black: String,
    event: String,
    date: String,
    result: String,
    review: review::Review,
}

fn progress<'a>(app: &'a AppHandle, stage: &'static str) -> impl Fn(usize, usize) + Sync + 'a {
    move |done, total| {
        let _ = app.emit("progress", (stage, done, total));
    }
}

/// The games in a PGN text, for choosing one to review.
#[tauri::command(async)]
fn list_pgn(text: String) -> Vec<String> {
    pgn::parse(&text).iter().map(|g| format!("{} - {}  {}  {}", g.tag("White"), g.tag("Black"), g.tag("Result"), g.tag("Date"))).collect()
}

#[tauri::command(async)]
fn review_game(app: AppHandle, state: State<AppState>, text: String, number: usize, depth: u32) -> Reply<GameReview> {
    reply((|| {
        let games = pgn::parse(&text);
        let g = games.get(number).ok_or_else(|| anyhow!("no readable game in that text"))?;
        if g.moves.is_empty() {
            return Err(anyhow!("that game has no readable moves"));
        }
        let store = state.store().ok();
        let cache = state.cache()?;
        let cache = cache.lock().unwrap();
        let review = review::review(&g.start, &g.moves, &engine_path()?, &cache, store.as_deref(), depth.clamp(8, 30), workers(), &progress(&app, "Analysing"))?;
        Ok(GameReview {
            white: g.tag("White").into(),
            black: g.tag("Black").into(),
            event: g.tag("Event").into(),
            date: g.tag("Date").into(),
            result: g.tag("Result").into(),
            review,
        })
    })())
}

#[tauri::command(async)]
fn find_leaks(app: AppHandle, state: State<AppState>, text: String, name: String, speed: String, since: String) -> Reply<(usize, Vec<leaks::Leak>)> {
    reply((|| {
        let games: Vec<_> = pgn::parse(&text).into_iter().filter(|g| games::matches(g, &speed, &since)).collect();
        let mine = games.iter().filter(|g| g.tag("White").eq_ignore_ascii_case(&name) || g.tag("Black").eq_ignore_ascii_case(&name)).count();
        if mine == 0 {
            return Err(anyhow!("none of those games was played by \"{name}\" with these filters"));
        }
        let cache = state.cache()?;
        let cache = cache.lock().unwrap();
        let found = leaks::find(&games, &name, &engine_path()?, &cache, workers(), &progress(&app, "Checking your moves"))?;
        Ok((mine, found))
    })())
}

#[tauri::command(async)]
fn download_engine() -> Reply<String> {
    reply((|| {
        let dir = engine::engine_dir().ok_or_else(|| anyhow!("no local data folder"))?;
        Ok(format!("Installed {}", engine::download(&dir)?.display()))
    })())
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[derive(Serialize)]
struct Status {
    games: Option<usize>,
    engine: Option<String>,
    problem: Option<String>,
}

#[tauri::command(async)]
fn status(state: State<AppState>) -> Status {
    let store = state.store();
    Status {
        games: store.as_ref().ok().map(|s| s.len()),
        problem: store.err().map(|e| format!("{e:#}")),
        engine: engine::find().map(|p| p.display().to_string()),
    }
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: Settings) -> Reply<()> {
    reply((|| {
        std::fs::write(state.data.join("settings.json"), serde_json::to_vec_pretty(&settings)?)?;
        *state.settings.lock().unwrap() = settings;
        *state.store.lock().unwrap() = None;
        *state.database.lock().unwrap() = None;
        state.explored.lock().unwrap().clear();
        Ok(())
    })())
}

/// A first database for someone without one: tournament games broadcast on Lichess, in a
/// folder of its own so that no other index is written over. The settings then point at it.
#[tauri::command(async)]
fn download_free_games(app: AppHandle, state: State<AppState>) -> Reply<String> {
    reply((|| {
        let out = state.data.join("lichess-index");
        *state.store.lock().unwrap() = None;
        state.explored.lock().unwrap().clear();
        let report = store::build_lichess(&out, store::DEFAULT_MAX_PLY, store::LICHESS_FILTER, &|stage, done, total| {
            let _ = app.emit("progress", (stage, done, total));
        })?;
        let settings = Settings { database: String::new(), index: out.display().to_string() };
        std::fs::write(state.data.join("settings.json"), serde_json::to_vec_pretty(&settings)?)?;
        *state.settings.lock().unwrap() = settings;
        *state.database.lock().unwrap() = None;
        *state.store.lock().unwrap() = None;
        Ok(format!("Ready: {} games from Lichess.", report.games))
    })())
}

#[tauri::command(async)]
fn build_index(app: AppHandle, state: State<AppState>) -> Reply<String> {
    reply((|| {
        let settings = state.settings.lock().unwrap().clone();
        *state.store.lock().unwrap() = None; // release the files being rebuilt
        state.explored.lock().unwrap().clear();
        let report = store::build(settings.database.as_ref(), settings.index.as_ref(), store::DEFAULT_MAX_PLY, None, &|stage, done, total| {
            let _ = app.emit("progress", (stage, done, total));
        })?;
        Ok(format!("Indexed {} games, {} positions.", report.games, report.positions))
    })())
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data)?;
            let settings = std::fs::read(data.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            app.manage(AppState { settings: Mutex::new(settings), data, ..Default::default() });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            position,
            explore_position,
            structures,
            evaluate,
            list_pgn,
            review_game,
            find_leaks,
            get_settings,
            save_settings,
            status,
            download_engine,
            build_index,
            download_free_games,
            games::search_games,
            games::game_pgn,
            database::db_search,
            database::link_games,
            database::game_view,
            database::pgn_view,
            database::similar_positions,
            lichess::lichess_puzzle_count,
            lichess::lichess_puzzle_download,
            lichess::open_lichess,
            lichess::tablebase,
            games::my_games_load,
            games::my_games_save,
            games::download_games,
            puzzles::puzzle_next,
            puzzles::puzzle_counts,
            puzzles::puzzle_mark,
            puzzles::puzzle_stop,
            puzzles::puzzle_mine,
            puzzles::set_games,
            puzzles::play_uci
        ])
        .run(tauri::generate_context!())
        .expect("the app failed to start");
}
