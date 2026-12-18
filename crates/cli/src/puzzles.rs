use analysis::puzzles::{mine, Games, Params, PgnGames, PuzzleDb, Stats, StoreGames};
use anyhow::{anyhow, Result};
use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess};
use std::path::Path;
use std::sync::atomic::AtomicBool;

#[allow(clippy::too_many_arguments)]
pub fn run(
    index: Option<&Path>,
    pgn: Option<&Path>,
    out: &Path,
    count: usize,
    mode: &str,
    min_elo: u16,
    max_elo: u16,
    games: usize,
    workers: Option<usize>,
    seed: u64,
    engine_path: Option<&Path>,
    tune: [Option<f64>; 5],
) -> Result<()> {
    let mut params = match mode {
        "fast" => Params::fast(),
        "thorough" => Params::thorough(),
        _ => return Err(anyhow!("mode is fast or thorough")),
    };
    if let Some(d) = tune[0] {
        params.gate_depth = d as u32;
    }
    if let Some(g) = tune[1] {
        params.gate_gap = g;
    }
    if let Some(d) = tune[2] {
        params.mid_depth = (d > 0.0).then_some(d as u32);
    }
    if let Some(d) = tune[3] {
        params.final_depth = d as u32;
    }
    if let Some(m) = tune[4] {
        params.margin = m;
    }
    let engine_path = engine_path.map(Path::to_path_buf).or_else(engine::find).ok_or_else(|| anyhow!("no Stockfish found, pass --engine"))?;
    let workers = workers.unwrap_or_else(|| std::thread::available_parallelism().map_or(2, |n| n.get() / 2).max(1));
    let db = PuzzleDb::open(out)?;
    let before = db.count()?;
    let store;
    let parsed;
    let source: Box<dyn Games> = match (index, pgn) {
        (Some(dir), _) => {
            store = store::Store::open(dir)?;
            Box::new(StoreGames::sample(&store, min_elo, max_elo, games, seed))
        }
        (None, Some(file)) => {
            parsed = analysis::pgn::parse(&std::fs::read_to_string(file)?);
            Box::new(PgnGames(&parsed))
        }
        _ => return Err(anyhow!("give --index or --pgn")),
    };
    eprintln!("{} games to draw from, {workers} engines, {mode} mode, aiming for {count} puzzles", source.count());
    let stop = AtomicBool::new(false);
    let show = |s: &Stats| {
        eprintln!(
            "  {:>5.0}s  {:>6} games  {:>8} positions ({:>4.0}/s)  {:>5} past the first check  {:>4} puzzles",
            s.secs, s.games, s.positions, s.positions as f64 / s.secs.max(0.001), s.gate_pass, s.found
        )
    };
    let s = mine(&*source, &engine_path, &params, workers, count, &stop, &db, &show)?;
    println!("\n{} puzzles in {:.1}s ({:.1}/s, {:.0}/hour), {} new in {} ({} before)", s.found, s.secs, s.found as f64 / s.secs, s.found as f64 / s.secs * 3600.0, s.inserted, out.display(), before);
    println!("{} games, {} positions at {:.0}/s", s.games, s.positions, s.positions as f64 / s.secs);
    let ms = |ns: u64, n: u64| if n == 0 { 0.0 } else { ns as f64 / 1e6 / n as f64 };
    let deep = if params.mid_depth.is_some() { s.mid_pass } else { s.gate_pass };
    println!("first check:  {:>6.1} ms each x {:>8}   passed {:>5.1}%", ms(s.gate_ns, s.positions), s.positions, 100.0 * s.gate_pass as f64 / s.positions.max(1) as f64);
    if params.mid_depth.is_some() {
        println!("middle check: {:>6.1} ms each x {:>8}   passed {:>5.1}%", ms(s.mid_ns, s.gate_pass), s.gate_pass, 100.0 * s.mid_pass as f64 / s.gate_pass.max(1) as f64);
    }
    println!("deep check:   {:>6.1} ms each x {:>8}   passed {:>5.1}%", ms(s.final_ns, deep), deep, 100.0 * s.found as f64 / deep.max(1) as f64);
    println!("engine time:  first {:.0}%  middle {:.0}%  deep {:.0}%", pct(s.gate_ns, &s), pct(s.mid_ns, &s), pct(s.final_ns, &s));
    println!("\nthree of them:");
    for p in db.sample(3, None)? {
        let pos: Chess = p.fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?;
        let mut line = pos.clone();
        let mut sans = Vec::new();
        for u in p.solution.iter().take(4) {
            let m = UciMove::from_ascii(u.as_bytes())?.to_move(&line)?;
            sans.push(SanPlus::from_move_and_play_unchecked(&mut line, m).to_string());
        }
        println!("  {}  [{}]  {} ({:.0}% win, +{:.0} over the next move)  rating ~{}\n    {}", p.fen, p.themes.join(", "), sans.join(" "), p.win * 100.0, p.gap * 100.0, p.rating, p.source);
    }
    Ok(())
}

fn pct(part: u64, s: &Stats) -> f64 {
    let all = (s.gate_ns + s.mid_ns + s.final_ns).max(1);
    100.0 * part as f64 / all as f64
}
