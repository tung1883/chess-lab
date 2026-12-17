use anyhow::{anyhow, bail, Result};
use shakmaty::fen::Fen;
use shakmaty::san::{San, SanPlus};
use shakmaty::{CastlingMode, Chess, Position};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::time::Instant;
use store::{position_hash, Filter, Store};

pub fn index(cbh: &Path, out: &Path, max_ply: u8, limit: Option<usize>) -> Result<()> {
    let t = Instant::now();
    let report = store::build(cbh, out, max_ply, limit, &|stage, done, total| {
        eprint!("\r{stage}: {done}/{total}          ");
        let _ = std::io::stderr().flush();
    })?;
    eprintln!();
    let bytes: u64 = walk(out);
    println!(
        "{} games, {} positions, {} records skipped, {:.1} GB, built in {:.0} s",
        report.games,
        report.positions,
        report.skipped,
        bytes as f64 / 1e9,
        t.elapsed().as_secs_f64()
    );
    Ok(())
}

fn walk(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| if e.path().is_dir() { walk(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) })
        .sum()
}

/// A position given as SAN moves ("e4 c5 Nf3") or as a FEN.
fn position(fen: Option<&str>, moves: Option<&str>) -> Result<Chess> {
    if let Some(f) = fen {
        return Ok(Fen::from_ascii(f.as_bytes())?.into_position(CastlingMode::Standard)?);
    }
    let mut pos = Chess::default();
    for token in moves.unwrap_or("").split_whitespace().filter(|t| !t.ends_with('.')) {
        let m = San::from_ascii(token.trim_end_matches(['+', '#']).as_bytes())?.to_move(&pos).map_err(|_| anyhow!("{token} is not legal there"))?;
        pos.play_unchecked(m);
    }
    Ok(pos)
}

pub fn query(dir: &Path, fen: Option<&str>, moves: Option<&str>, filter: Filter) -> Result<()> {
    let store = Store::open(dir)?;
    let pos = position(fen, moves)?;
    let t = Instant::now();
    let stats = store.query(&pos, &filter);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let [w, d, b, _] = stats.results;
    println!("{} games  (white {w}, draw {d}, black {b})  in {ms:.1} ms", stats.games);
    for s in stats.moves.iter().take(12) {
        let Some(m) = cbh::to_move(&pos, s.mv) else { continue };
        let [w, d, b, _] = s.results;
        let n = s.games() as f64;
        println!(
            "  {:8} {:>9}   {:>3.0}% {:>3.0}% {:>3.0}%",
            SanPlus::from_move(pos.clone(), m).to_string(),
            s.games(),
            100.0 * w as f64 / n,
            100.0 * d as f64 / n,
            100.0 * b as f64 / n
        );
    }
    for hit in stats.hits.iter().take(3) {
        let r = store.record(hit.game);
        println!("  e.g. {} - {}, {}", store.player(r.white), store.player(r.black), r.year);
    }
    Ok(())
}

/// Compares the index with a brute-force replay, straight from the .cbh, of its first records.
pub fn check(dir: &Path, cbh_path: &Path, records: usize, samples: usize) -> Result<()> {
    let store = Store::open(dir)?;
    let db = cbh::Database::open(cbh_path)?;
    // game numbers in the store follow record order, counting decodable games only
    let mut games = Vec::new();
    for i in 1..db.len().min(records + 1) {
        if let Ok(g) = db.game(db.header(i)) {
            let mut pos = g.start.clone();
            let mut seen = Vec::new();
            for raw in g.tree.mainline().take(store.max_ply as usize) {
                let Some(m) = cbh::to_move(&pos, raw) else { break };
                pos.play_unchecked(m);
                seen.push((position_hash(&pos), pos.clone()));
            }
            games.push(seen);
        }
    }
    let mut wanted: HashMap<u64, HashSet<u32>> = HashMap::new();
    let step = (games.len() / samples.max(1)).max(1);
    for (n, g) in games.iter().step_by(step).enumerate() {
        if let Some((h, _)) = g.get((n * 7) % g.len().max(1)) {
            wanted.insert(*h, HashSet::new());
        }
    }
    for (id, g) in games.iter().enumerate() {
        for (h, _) in g {
            if let Some(set) = wanted.get_mut(h) {
                set.insert(id as u32);
            }
        }
    }
    let mut bad = 0;
    for (h, expected) in &wanted {
        let found: HashSet<u32> = store.lookup(*h).into_iter().map(|x| x.game).filter(|&g| (g as usize) < games.len()).collect();
        bad += usize::from(found != *expected);
    }
    println!("{} positions checked against {} replayed games: {} differ", wanted.len(), games.len(), bad);
    if bad > 0 {
        bail!("the index does not match");
    }
    Ok(())
}
