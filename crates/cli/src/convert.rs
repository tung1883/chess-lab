use anyhow::Result;
use cbh::{Database, Skip};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

const CHUNK: usize = 20_000;

/// "1995.??.??" style, as PGN wants unknown parts.
pub fn pgn_date((y, m, d): (u16, u8, u8)) -> String {
    let part = |v: u16, width: usize| if v == 0 { "?".repeat(width) } else { format!("{v:0width$}") };
    format!("{}.{}.{}", part(y, 4), part(m as u16, 2), part(d as u16, 2))
}

fn tag(out: &mut String, key: &str, value: &str) {
    out.push_str(&format!("[{key} \"{}\"]\n", value.replace('\\', "\\\\").replace('"', "\\\"")));
}

fn one(db: &Database, i: usize) -> Result<String, Skip> {
    let h = db.header(i);
    let game = db.game(h)?;
    let notes = db.annotations(i).unwrap_or_default();
    let moves = cbh::annotated_movetext(&game.start, &game.tree, &notes).ok_or(Skip::Corrupt("illegal move"))?;
    let (event, site) = db.tournament(h.tournament_id());
    let (round, sub) = h.round();
    let mut s = String::new();
    tag(&mut s, "Event", &event);
    tag(&mut s, "Site", &site);
    tag(&mut s, "Date", &pgn_date(h.date()));
    tag(&mut s, "Round", &if sub != 0 { format!("{round}({sub})") } else { round.to_string() });
    tag(&mut s, "White", &db.player(h.white_id()));
    tag(&mut s, "Black", &db.player(h.black_id()));
    tag(&mut s, "Result", h.result().pgn());
    if let Some(e) = h.eco() {
        tag(&mut s, "ECO", &cbh::eco_name(e));
    }
    if h.white_elo() != 0 {
        tag(&mut s, "WhiteElo", &h.white_elo().to_string());
    }
    if h.black_elo() != 0 {
        tag(&mut s, "BlackElo", &h.black_elo().to_string());
    }
    if let Some(fen) = &game.fen {
        tag(&mut s, "SetUp", "1");
        tag(&mut s, "FEN", fen);
    }
    s.push('\n');
    if !moves.is_empty() {
        s.push_str(&moves);
        s.push(' ');
    }
    s.push_str(h.result().pgn());
    s.push_str("\n\n");
    Ok(s)
}

pub fn reason(s: Skip) -> &'static str {
    match s {
        Skip::NotAGame => "not a game",
        Skip::Deleted => "deleted",
        Skip::NotEncoded => "not encoded",
        Skip::Chess960 => "Chess960",
        Skip::SpecialEncoding => "special encoding",
        Skip::Corrupt(why) => why,
    }
}

pub fn convert(cbh: &Path, pgn: &Path, limit: Option<usize>) -> Result<()> {
    let db = Database::open(cbh)?;
    let end = limit.map_or(db.len(), |n| (n + 1).min(db.len()));
    let mut out = BufWriter::new(File::create(pgn)?);
    let (mut written, mut skipped) = (0usize, BTreeMap::<&str, usize>::new());
    let t = Instant::now();
    for start in (1..end).step_by(CHUNK) {
        let games: Vec<_> = (start..(start + CHUNK).min(end)).into_par_iter().map(|i| one(&db, i)).collect();
        for g in games {
            match g {
                Ok(text) => {
                    out.write_all(text.as_bytes())?;
                    written += 1;
                }
                Err(s) => *skipped.entry(reason(s)).or_default() += 1,
            }
        }
        eprint!("\r{}/{} records", (start + CHUNK).min(end) - 1, end - 1);
    }
    out.flush()?;
    eprintln!();
    println!("{written} games written in {:.1} s; skipped: {skipped:?}", t.elapsed().as_secs_f64());
    Ok(())
}

pub fn dump(cbh: &Path, from: usize, step: usize, count: usize) -> Result<()> {
    let db = Database::open(cbh)?;
    for i in (from..db.len()).step_by(step.max(1)).take(count) {
        if let Ok(game) = db.game(db.header(i)) {
            if let Some(m) = cbh::movetext(&game.start, &game.tree, true) {
                println!("{i}\t{m}");
            }
        }
    }
    Ok(())
}
