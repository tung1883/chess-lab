use analysis::{explore, plans, structure};
use anyhow::Result;
use shakmaty::san::SanPlus;
use std::io::Write;
use std::path::Path;
use std::time::Instant;
use store::{Filter, Store};

pub fn plans(dir: &Path, moves: &str, min_elo: u16, dump: Option<&Path>) -> Result<()> {
    let store = Store::open(dir)?;
    let sans: Vec<&str> = moves.split_whitespace().filter(|t| !t.ends_with('.')).collect();
    let pos = explore::play(&sans)?;
    let t = Instant::now();
    let stats = store.query(&pos, &Filter { min_elo, ..Default::default() });
    let query_ms = t.elapsed().as_millis();
    let samples = explore::samples(&store, &pos, &stats.hits, explore::SAMPLE);
    let found = plans::mine(&pos, &samples);
    eprintln!("{} games, query {query_ms} ms, total {} ms", stats.games, t.elapsed().as_millis());
    if let Some(path) = dump {
        let mut out = std::fs::File::create(path)?;
        for s in &samples {
            let mut p = pos.clone();
            let sans: Vec<String> = s.moves.iter().map(|&m| SanPlus::from_move_and_play_unchecked(&mut p, m).to_string()).collect();
            writeln!(out, "{}\t{}", s.result, sans.join(" "))?;
        }
    }
    println!("{}", serde_json::to_string(&found)?);
    Ok(())
}

pub fn structures(dir: &Path, moves: &str, part: usize, parts: usize, sample: usize) -> Result<()> {
    let store = Store::open(dir)?;
    let sans: Vec<&str> = moves.split_whitespace().filter(|t| !t.ends_with('.')).collect();
    let pos = explore::play(&sans)?;
    let t = Instant::now();
    let stats = store.query(&pos, &Filter { min_elo: 2200, ..Default::default() });
    let hits: Vec<_> = stats.hits.iter().skip(part).step_by(parts.max(1)).copied().collect();
    let sampled = explore::samples(&store, &pos, &hits, sample);
    if std::env::var_os("LAB_CENSUS").is_some() {
        let all = structure::census(&pos, sans.len(), &sampled);
        let total: usize = all.iter().map(|x| x.1).sum();
        eprintln!("{} names over {total} games", all.len());
        for (name, n) in all.iter().take(45) {
            eprintln!("{:5.1}%  {name}", 100.0 * *n as f64 / total as f64);
        }
    }
    let found = structure::group(&pos, sans.len(), &sampled);
    eprintln!("{} games, {} ms", stats.games, t.elapsed().as_millis());
    println!("{}", serde_json::to_string(&found)?);
    Ok(())
}
