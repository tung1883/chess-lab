//! Stockfish: finding it, and running several copies over many positions.

mod install;
mod score;
mod uci;

pub use install::{download, engine_dir};
pub use score::Score;
pub use uci::{Analysis, Analyzer, Engine, EngineOpts};

use anyhow::{anyhow, Result};
use shakmaty::Chess;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// `$STOCKFISH_PATH`, then a copy this app or spiel downloaded, then `stockfish` on PATH.
pub fn find() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("STOCKFISH_PATH").map(PathBuf::from) {
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(p) = engine_dir().map(|d| d.join("stockfish.exe")).filter(|p| p.is_file()) {
        return Some(p);
    }
    if let Some(p) = std::env::var_os("APPDATA").map(|a| Path::new(&a).join("spiel").join("engine").join("stockfish.exe")) {
        if p.is_file() {
            return Some(p);
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join("stockfish.exe")).find(|p| p.is_file())
}

/// Analyses every position, `workers` single-threaded engines at once. Results keep the input
/// order. `progress` is called with the number finished.
pub fn analyze_all(
    path: &Path,
    positions: &[Chess],
    depth: u32,
    lines: u32,
    workers: usize,
    progress: &(dyn Fn(usize) + Sync),
) -> Result<Vec<Vec<Analysis>>> {
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let out: Vec<Mutex<Vec<Analysis>>> = positions.iter().map(|_| Mutex::new(Vec::new())).collect();
    std::thread::scope(|scope| -> Result<()> {
        let handles: Vec<_> = (0..workers.clamp(1, positions.len().max(1)))
            .map(|_| {
                scope.spawn(|| -> Result<()> {
                    let mut engine = Engine::spawn(path, EngineOpts { threads: 1, hash_mb: 64 })?;
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(pos) = positions.get(i) else { return Ok(()) };
                        *out[i].lock().unwrap() = engine.analyze(pos, depth, lines, 0)?;
                        progress(done.fetch_add(1, Ordering::Relaxed) + 1);
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().map_err(|_| anyhow!("an engine worker crashed"))??;
        }
        Ok(())
    })?;
    Ok(out.into_iter().map(|m| m.into_inner().unwrap()).collect())
}
