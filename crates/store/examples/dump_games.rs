//! Writes sampled strong decisive games as UCI move lists, for engine experiments:
//! `cargo run --release -p store --example dump_games -- <index> <count> <min_elo> <max_elo> > games.txt`
//! (both players inside the Elo range).
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Position};
use store::Store;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let store = Store::open(std::path::Path::new(&args[1])).unwrap();
    let want: usize = args[2].parse().unwrap();
    let (lo, hi): (u16, u16) = (args[3].parse().unwrap(), args[4].parse().unwrap());
    let (mut found, mut seen) = (0, 0u64);
    for id in 0..store.len() as u32 {
        let r = store.record(id);
        if r.white_elo < lo || r.black_elo < lo || r.white_elo > hi || r.black_elo > hi || r.result > 2 || r.result == 1 || r.plies < 50 || r.plies > 140 || store.start_fen(id).is_some() {
            continue;
        }
        seen += 1;
        if seen % 97 != 0 {
            continue;
        }
        let mut pos = store.start(id);
        let mut out = Vec::new();
        for raw in store.moves(id) {
            let Some(m) = cbh::to_move(&pos, raw) else { break };
            out.push(UciMove::from_move(m, CastlingMode::Standard).to_string());
            pos.play_unchecked(m);
        }
        println!("{} {}", r.result, out.join(" "));
        found += 1;
        if found == want {
            break;
        }
    }
}
