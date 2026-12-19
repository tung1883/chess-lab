//! Position search results, PGN export and downloading a player's games.

use crate::{reply, walk, AppState, Reply};
use analysis::pgn::PgnGame;
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use shakmaty::san::SanPlus;
use shakmaty::Position;
use store::{Filter, Hit, Store};
use tauri::{AppHandle, Emitter, State};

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
    eco: String,
    annotated: bool,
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

pub fn result_text(r: u8) -> &'static str {
    ["1-0", "1/2-1/2", "0-1", "*"][r.min(3) as usize]
}

pub fn row(store: &Store, hit: Hit) -> GameRow {
    let r = store.record(hit.game);
    GameRow {
        eco: if r.eco == 0 { String::new() } else { cbh::eco_name(r.eco - 1) },
        annotated: store.link_of(hit.game).is_some_and(|l| l.1),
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

pub fn export(store: &Store, id: u32) -> Result<String> {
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
        if store.start(id).castles().mode().is_chess960() {
            out += "[Variant \"Chess960\"]\n";
        }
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

/// (year, month) of an archive address ending ".../2024/03".
fn month_of(url: &str) -> (i64, i64) {
    let mut parts = url.rsplit('/');
    let month = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    (parts.next().and_then(|v| v.parse().ok()).unwrap_or(0), month)
}

/// (year, month) of a time in milliseconds since 1970.
fn month(ms: u64) -> (i64, i64) {
    // Howard Hinnant's civil-from-days
    let z = (ms / 86_400_000) as i64 + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + z.div_euclid(146_097) * 400 + i64::from(m <= 2), m)
}

/// The downloaded games kept between runs, for syncing.
#[tauri::command(async)]
pub fn my_games_load(state: State<AppState>) -> Reply<String> {
    reply(Ok(std::fs::read_to_string(state.data.join("my-games.pgn")).unwrap_or_default()))
}

#[tauri::command(async)]
pub fn my_games_save(state: State<AppState>, text: String) -> Reply<()> {
    reply(std::fs::write(state.data.join("my-games.pgn"), text).map_err(Into::into))
}

/// Upper bound on one response, so a runaway answer cannot fill the memory. A busy Lichess account is a few hundred MB.
const LIMIT: u64 = 2 << 30;

/// One GET. A 429 means the site asked us to slow down, so wait and try again a few times.
fn get(url: &str) -> Result<ureq::Response> {
    let mut wait = 5;
    for attempt in 0..4 {
        match ureq::get(url).set("User-Agent", "chess-lab").call() {
            Ok(r) => return Ok(r),
            Err(ureq::Error::Status(429, _)) if attempt < 3 => {
                std::thread::sleep(std::time::Duration::from_secs(wait));
                wait *= 3;
            }
            Err(ureq::Error::Status(404, _)) => return Err(anyhow!("that user was not found")),
            Err(ureq::Error::Status(429, _)) => return Err(anyhow!("the site is asking us to slow down, try again in a few minutes")),
            Err(e) => return Err(e.into()),
        }
    }
    unreachable!()
}

fn fetch(url: &str) -> Result<String> {
    let mut text = String::new();
    std::io::Read::read_to_string(&mut std::io::Read::take(get(url)?.into_reader(), LIMIT), &mut text)?;
    Ok(text)
}

/// Every game of a user, however many. `progress(done, total)`: months fetched of all months for
/// chess.com; games received so far (total 0) for Lichess, which streams everything in one answer.
/// `since` (milliseconds) limits it to games from then on; 0 for all of them.
fn download(site: &str, user: &str, since: u64, progress: &dyn Fn(usize, usize)) -> Result<String> {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(anyhow!("that is not a user name"));
    }
    match site {
        "lichess" => {
            use std::io::Read;
            let from = if since > 0 { format!("&since={since}") } else { String::new() };
            let mut reader = get(&format!("https://lichess.org/api/games/user/{user}?opening=true{from}"))?.into_reader().take(LIMIT);
            let (mut bytes, mut chunk, mut games) = (Vec::new(), [0u8; 1 << 16], 0);
            loop {
                let n = reader.read(&mut chunk)?;
                if n == 0 {
                    break;
                }
                games += chunk[..n].windows(7).filter(|w| w == b"[Event ").count();
                bytes.extend_from_slice(&chunk[..n]);
                progress(games, 0);
            }
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
        "chess.com" => {
            let list: serde_json::Value = serde_json::from_str(&fetch(&format!("https://api.chess.com/pub/player/{user}/games/archives"))?)?;
            let months: Vec<&str> = list["archives"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).filter(|u| u.starts_with("https://api.chess.com/")).filter(|u| since == 0 || month_of(u) >= month(since)).collect()).unwrap_or_default();
            let mut all = String::new();
            // newest month first, one request at a time as chess.com asks
            for (i, url) in months.iter().rev().enumerate() {
                progress(i, months.len());
                let month: serde_json::Value = serde_json::from_str(&fetch(url)?)?;
                for game in month["games"].as_array().into_iter().flatten() {
                    if let Some(pgn) = game["pgn"].as_str() {
                        all += pgn;
                        all += "\n\n";
                    }
                }
            }
            progress(months.len(), months.len());
            Ok(all)
        }
        _ => Err(anyhow!("unknown site")),
    }
}

/// Sends the user name to the chosen site; only ever called from the Download button.
#[tauri::command(async)]
pub fn download_games(app: AppHandle, site: String, user: String, since: Option<u64>) -> Reply<String> {
    reply(download(&site, user.trim(), since.unwrap_or(0), &|done, total| {
        let _ = app.emit("progress", ("Downloading", done, total));
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn months_from_times() {
        assert_eq!(super::month(1_704_067_200_000), (2024, 1));
        assert_eq!(super::month(1_709_251_199_000), (2024, 2));
        assert_eq!(super::month_of("https://api.chess.com/pub/player/x/games/2024/03"), (2024, 3));
    }

    /// Network test, run by hand: `cargo test download_all -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn download_all_chesscom() {
        let seen = std::cell::Cell::new((0, 0));
        let text = super::download("chess.com", "magnuscarlsen", 0, &|d, t| seen.set((d, t))).unwrap();
        let games = text.matches("[Event ").count();
        println!("{games} games, last progress {:?}", seen.get());
        assert!(games > 100 && seen.get().0 == seen.get().1 && seen.get().1 > 6);
    }

    /// Same for Lichess, with a small public account (about 226 games when checked).
    #[test]
    #[ignore]
    fn download_all_lichess() {
        let seen = std::cell::Cell::new((0, 0));
        let text = super::download("lichess", "neio", 0, &|d, t| seen.set((d, t))).unwrap();
        let games = text.matches("[Event ").count();
        println!("{games} games, last progress {:?}", seen.get());
        assert!(games > 150 && seen.get() == (games, 0));
    }
}
