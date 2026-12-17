//! Position search results, PGN export and downloading a player's games.

use crate::{reply, walk, AppState, Reply};
use analysis::pgn::PgnGame;
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use shakmaty::san::SanPlus;
use shakmaty::Position;
use store::{Filter, Hit, Store};
use tauri::State;

const PAGE: usize = 50;

#[derive(Deserialize)]
pub struct Search {
    min_elo: u16,
    year_from: u16,
    year_to: u16,
    player: String,
    /// "", "1-0", "1/2-1/2" or "0-1"
    result: String,
}

#[derive(Serialize)]
pub struct GameRow {
    id: u32,
    ply: u8,
    white: String,
    black: String,
    white_elo: u16,
    black_elo: u16,
    year: u16,
    event: String,
    result: &'static str,
}

#[derive(Serialize)]
pub struct Found {
    total: u64,
    results: [u64; 3],
    rows: Vec<GameRow>,
}

fn result_text(r: u8) -> &'static str {
    ["1-0", "1/2-1/2", "0-1", "*"][r.min(3) as usize]
}

fn row(store: &Store, hit: Hit) -> GameRow {
    let r = store.record(hit.game);
    GameRow {
        id: hit.game,
        ply: hit.ply,
        white: store.player(r.white),
        black: store.player(r.black),
        white_elo: r.white_elo,
        black_elo: r.black_elo,
        year: r.year,
        event: store.event(r.event).0,
        result: result_text(r.result),
    }
}

#[tauri::command(async)]
pub fn search_games(state: State<AppState>, fen: Option<String>, sans: Vec<String>, search: Search, page: usize) -> Reply<Found> {
    reply((|| {
        let (pos, _) = walk(fen.as_deref(), &sans)?;
        let store = state.store()?;
        let filter = Filter {
            min_elo: search.min_elo,
            years: (search.year_from > 0 || search.year_to > 0)
                .then(|| (search.year_from, if search.year_to == 0 { u16::MAX } else { search.year_to })),
            player: Some(search.player.trim().to_string()).filter(|p| !p.is_empty()),
            result: ["1-0", "1/2-1/2", "0-1"].iter().position(|r| *r == search.result).map(|i| i as u8),
        };
        let mut stats = store.query(&pos, &filter);
        // strongest games first
        stats.hits.sort_by_cached_key(|h| {
            let r = store.record(h.game);
            std::cmp::Reverse((r.white_elo as u32 + r.black_elo as u32, r.year))
        });
        let [w, d, b, _] = stats.results;
        let rows = stats.hits.iter().skip(page * PAGE).take(PAGE).map(|&h| row(&store, h)).collect();
        Ok(Found { total: stats.games, results: [w, d, b], rows })
    })())
}

fn export(store: &Store, id: u32) -> Result<String> {
    if id as usize >= store.len() {
        return Err(anyhow!("no such game"));
    }
    let r = store.record(id);
    let mut pos = store.start(id);
    let mut moves = String::new();
    for (i, raw) in store.moves(id).into_iter().enumerate() {
        let Some(m) = cbh::to_move(&pos, raw) else { break };
        if pos.turn().is_white() {
            moves += &format!("{}. ", pos.fullmoves());
        } else if i == 0 {
            moves += &format!("{}... ", pos.fullmoves());
        }
        moves += &format!("{} ", SanPlus::from_move_and_play_unchecked(&mut pos, m));
    }
    let (event, site) = store.event(r.event);
    let date = |v: u16, w: usize| if v == 0 { "?".repeat(w) } else { format!("{v:0w$}") };
    let mut out = String::new();
    for (k, v) in [
        ("Event", event),
        ("Site", site),
        ("Date", format!("{}.{}.{}", date(r.year, 4), date(r.month as u16, 2), date(r.day as u16, 2))),
        ("White", store.player(r.white)),
        ("Black", store.player(r.black)),
        ("Result", result_text(r.result).to_string()),
        ("WhiteElo", r.white_elo.to_string()),
        ("BlackElo", r.black_elo.to_string()),
    ] {
        out += &format!("[{k} \"{}\"]\n", v.replace('\\', "\\\\").replace('"', "\\\""));
    }
    if let Some(fen) = store.start_fen(id) {
        out += &format!("[SetUp \"1\"]\n[FEN \"{fen}\"]\n");
    }
    Ok(format!("{out}\n{moves}{}\n", result_text(r.result)))
}

#[tauri::command(async)]
pub fn game_pgn(state: State<AppState>, id: u32) -> Reply<String> {
    reply(state.store().and_then(|s| export(&s, id)))
}

/// Keeps games of a speed ("", "bullet", "blitz", "rapid") played on or after `since` (YYYY-MM-DD).
pub fn matches(game: &PgnGame, speed: &str, since: &str) -> bool {
    let date = match game.tag("UTCDate") {
        "" => game.tag("Date"),
        d => d,
    }
    .replace('.', "-");
    if !since.is_empty() && date.as_str() < since {
        return false;
    }
    if speed.is_empty() {
        return true;
    }
    // TimeControl is "base+increment" in seconds; the cut-offs are Lichess's
    let mut parts = game.tag("TimeControl").split('+');
    let Some(base) = parts.next().and_then(|b| b.parse::<u32>().ok()) else { return false };
    let increment: u32 = parts.next().and_then(|i| i.parse().ok()).unwrap_or(0);
    speed == match base + 40 * increment {
        0..=179 => "bullet",
        180..=479 => "blitz",
        _ => "rapid",
    }
}

fn fetch(url: &str) -> Result<String> {
    let response = ureq::get(url).set("User-Agent", "chess-lab").call()?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(response.into_reader(), 200 << 20), &mut text)?;
    Ok(text)
}

fn download(site: &str, user: &str) -> Result<String> {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(anyhow!("that is not a user name"));
    }
    match site {
        "lichess" => fetch(&format!("https://lichess.org/api/games/user/{user}?max=1000")),
        "chess.com" => {
            let list: serde_json::Value = serde_json::from_str(&fetch(&format!("https://api.chess.com/pub/player/{user}/games/archives"))?)?;
            let months: Vec<&str> = list["archives"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
            let mut all = String::new();
            // the latest six months
            for url in months.iter().rev().take(6).filter(|u| u.starts_with("https://api.chess.com/")) {
                let month: serde_json::Value = serde_json::from_str(&fetch(url)?)?;
                for game in month["games"].as_array().into_iter().flatten() {
                    if let Some(pgn) = game["pgn"].as_str() {
                        all += pgn;
                        all += "\n\n";
                    }
                }
            }
            Ok(all)
        }
        _ => Err(anyhow!("unknown site")),
    }
}

/// Sends the user name to the chosen site; only ever called from the Download button.
#[tauri::command(async)]
pub fn download_games(site: String, user: String) -> Reply<String> {
    reply(download(&site, user.trim()))
}
