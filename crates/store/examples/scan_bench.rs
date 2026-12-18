//! Timing for engine-free tactic spotting over the index: `cargo run --release -p store --example scan_bench -- <index> [stride]`.
use rayon::prelude::*;
use shakmaty::{Chess, Color, Position, Role};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;
use store::Store;

fn material(pos: &Chess) -> i32 {
    let b = pos.board();
    let side = |c: Color| {
        [(Role::Pawn, 1), (Role::Knight, 3), (Role::Bishop, 3), (Role::Rook, 5), (Role::Queen, 9)]
            .iter()
            .map(|&(r, v)| b.by_piece(r.of(c)).count() as i32 * v)
            .sum::<i32>()
    };
    side(Color::White) - side(Color::Black)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let store = Store::open(std::path::Path::new(&args[1])).unwrap();
    let stride: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(7);
    let ids: Vec<u32> = (0..store.len() as u32).step_by(stride).collect();
    let (games, plies, gain, combo, mates, strong_combo, sac, strong_sac) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    let t = Instant::now();
    ids.par_iter().for_each(|&id| {
        let r = store.record(id);
        let mut pos = store.start(id);
        let mut d = vec![material(&pos)]; // d[k] = material after k plies (white minus black)
        let mut white_to_move = Vec::new();
        let mut last_mate = false;
        for raw in store.moves(id) {
            let Some(m) = cbh::to_move(&pos, raw) else { break };
            white_to_move.push(pos.turn().is_white());
            pos.play_unchecked(m);
            d.push(material(&pos));
        }
        if pos.is_checkmate() {
            last_mate = true;
        }
        let n = d.len() - 1;
        let strong = r.white_elo >= 2300 && r.black_elo >= 2300;
        let (mut g, mut c, mut sc) = (0u64, 0u64, 0u64);
        for i in 12..n.saturating_sub(3) {
            let s = if white_to_move[i] { 1 } else { -1 };
            let before = s * d[i];
            let after = s * d[i + 3];
            let dip = s * d[i + 2]; // after the opponent's reply
            // a real sacrifice after a quiet move: down 2+ after the reply, then up 3+ from there
            // a quiet move after a quiet move that wins a clear 3+ net within three plies
            if d[i] == d[i - 1] && d[i + 1] == d[i] && after - before >= 3 && before.abs() <= 3 {
                sc += 1;
            }
            if after - before >= 2 {
                g += 1;
                if dip - before <= -1 {
                    c += 1;
                }
            }
        }
        games.fetch_add(1, Relaxed);
        plies.fetch_add(n as u64, Relaxed);
        gain.fetch_add(g, Relaxed);
        combo.fetch_add(c, Relaxed);
        sac.fetch_add(sc, Relaxed);
        if strong {
            strong_sac.fetch_add(sc, Relaxed);
        }
        if strong {
            strong_combo.fetch_add(c, Relaxed);
        }
        if last_mate {
            mates.fetch_add(1, Relaxed);
        }
    });
    let s = t.elapsed().as_secs_f64();
    let (g, p) = (games.load(Relaxed) as f64, plies.load(Relaxed) as f64);
    println!("{} games, {:.0} plies in {s:.1}s: {:.0} games/s, {:.1}M plies/s ({} threads)", g, p, g / s, p / s / 1e6, rayon::current_num_threads());
    println!("  gain>=2 within 3 plies: {} ({:.1} per 1000 games)", gain.load(Relaxed), gain.load(Relaxed) as f64 / g * 1000.0);
    println!("  sacrifice-then-recoup:  {} ({:.1} per 1000 games), of which both players >=2300: {}", combo.load(Relaxed), combo.load(Relaxed) as f64 / g * 1000.0, strong_combo.load(Relaxed));
    println!("  quiet move, quiet before, wins 3+ net, not already decided: {} ({:.1} per 1000 games), both >=2300: {}", sac.load(Relaxed), sac.load(Relaxed) as f64 / g * 1000.0, strong_sac.load(Relaxed));
    println!("  games ending in mate:   {} ({:.1}%)", mates.load(Relaxed), mates.load(Relaxed) as f64 / g * 100.0);
}
