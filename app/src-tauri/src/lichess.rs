//! Everything that talks to Lichess. Each command sends only what its button says: nothing here
//! runs on its own.

use crate::{reply, walk, AppState, Reply};
use analysis::lichess::{self, LichessDb};
use anyhow::anyhow;
use serde::Serialize;
use std::io::Read;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};

pub fn puzzle_file(state: &AppState) -> PathBuf {
    state.data.join("lichess-puzzles.db")
}

#[tauri::command(async)]
pub fn lichess_puzzle_count(state: State<AppState>) -> Reply<usize> {
    reply((|| {
        let file = puzzle_file(&state);
        if file.is_file() { LichessDb::open(&file)?.count() } else { Ok(0) }
    })())
}

struct Counted<R>(R, u64, u64, Box<dyn Fn(u64, u64) + Send>);

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(buf)?;
        let before = self.1 >> 22;
        self.1 += n as u64;
        if self.1 >> 22 != before {
            (self.3)(self.1, self.2);
        }
        Ok(n)
    }
}

#[tauri::command(async)]
pub fn lichess_puzzle_download(app: AppHandle, state: State<AppState>) -> Reply<usize> {
    reply((|| {
        let response = ureq::get(lichess::URL).set("User-Agent", "chess-lab").call()?;
        let total = response.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
        let handle = app.clone();
        let source = Counted(response.into_reader(), 0, total, Box::new(move |done, total| {
            let _ = handle.emit("progress", ("Lichess puzzles", (done >> 20) as usize, (total >> 20) as usize));
        }));
        lichess::import(source, &puzzle_file(&state), &|_| {})
    })())
}

/// Opens a Lichess page in the web browser.
#[tauri::command]
pub fn open_lichess(url: String) -> Reply<()> {
    reply((|| {
        let plain = url.chars().all(|c| c.is_ascii_alphanumeric() || "/_-.:+#=?&%,".contains(c));
        if !url.starts_with("https://lichess.org/") || !plain {
            return Err(anyhow!("not a Lichess address"));
        }
        let (program, args): (&str, &[&str]) = if cfg!(windows) {
            ("rundll32", &["url.dll,FileProtocolHandler"])
        } else if cfg!(target_os = "macos") {
            ("open", &[])
        } else {
            ("xdg-open", &[])
        };
        std::process::Command::new(program).args(args).arg(&url).spawn()?;
        Ok(())
    })())
}

#[derive(Serialize)]
pub struct Verdict {
    /// "win", "draw", "loss" and the like, for the side to move.
    category: String,
    /// The moves, best first, each with the result for the side to move after playing it.
    moves: Vec<(String, String)>,
}

fn flip(category: &str) -> &str {
    match category {
        "win" => "loss",
        "loss" => "win",
        "cursed-win" => "blessed-loss",
        "blessed-loss" => "cursed-win",
        "maybe-win" => "maybe-loss",
        "maybe-loss" => "maybe-win",
        other => other,
    }
}

#[tauri::command(async)]
pub fn tablebase(fen: String) -> Reply<Verdict> {
    reply((|| {
        let (pos, view) = walk(Some(&fen), &[])?;
        if shakmaty::Position::board(&pos).occupied().count() > 7 {
            return Err(anyhow!("tablebases cover seven pieces or fewer"));
        }
        let found: serde_json::Value = serde_json::from_str(
            &ureq::get("https://tablebase.lichess.ovh/standard").query("fen", &view.fen).set("User-Agent", "chess-lab").call()?.into_string()?,
        )?;
        let text = |v: &serde_json::Value| v.as_str().unwrap_or("unknown").to_string();
        Ok(Verdict {
            category: text(&found["category"]),
            moves: found["moves"].as_array().into_iter().flatten().map(|m| (text(&m["san"]), flip(&text(&m["category"])).to_string())).collect(),
        })
    })())
}
