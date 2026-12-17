//! Differential test: cbh2pgn's SQLite export keys each game by a hash of players, date, result
//! and main line. Every game this decoder produces must hash to one of those keys.

use crate::convert::reason;
use anyhow::Result;
use cbh::{Database, Skip};
use rayon::prelude::*;
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::time::Instant;

fn key(hex: &str) -> u128 {
    u128::from_str_radix(&hex[..32], 16).unwrap_or(0)
}

fn hash(db: &Database, i: usize) -> Result<u128, Skip> {
    let h = db.header(i);
    let game = db.game(h)?;
    let moves = cbh::movetext(&game.start, &game.tree, false).ok_or(Skip::Corrupt("illegal move"))?;
    let (y, m, d) = h.date();
    let text = format!(
        "{}|{}|{y:04}.{m:02}.{d:02}|{}|{moves}",
        db.player(h.white_id()).trim().to_lowercase(),
        db.player(h.black_id()).trim().to_lowercase(),
        h.result().pgn(),
    );
    let digest = Sha256::digest(text.as_bytes());
    Ok(u128::from_be_bytes(digest[..16].try_into().unwrap()))
}

pub fn verify(cbh: &Path, sqlite: &Path) -> Result<()> {
    let t = Instant::now();
    let con = Connection::open_with_flags(sqlite, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut expected = HashSet::with_capacity(11_000_000);
    let mut stmt = con.prepare("SELECT game_hash FROM games")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        expected.insert(key(&row.get::<_, String>(0)?));
    }
    println!("{} expected games loaded in {:.0} s", expected.len(), t.elapsed().as_secs_f64());

    let db = Database::open(cbh)?;
    let t = Instant::now();
    let results: Vec<_> = (1..db.len()).into_par_iter().map(|i| hash(&db, i)).collect();
    let secs = t.elapsed().as_secs_f64();
    let (mut ok, mut missing, mut skipped) = (0usize, Vec::new(), BTreeMap::<&str, usize>::new());
    let mut seen = HashSet::with_capacity(expected.len());
    for (n, r) in results.into_iter().enumerate() {
        match r {
            Ok(k) if expected.contains(&k) => {
                ok += 1;
                seen.insert(k);
            }
            Ok(_) => missing.push(n + 1),
            Err(s) => *skipped.entry(reason(s)).or_default() += 1,
        }
    }
    println!("decoded {} records in {secs:.1} s ({:.0} per second)", db.len() - 1, (db.len() - 1) as f64 / secs);
    println!("matching: {ok}   not in the export: {}   export games never produced: {}", missing.len(), expected.len() - seen.len());
    println!("skipped: {skipped:?}");
    println!("first mismatching records: {:?}", &missing[..missing.len().min(20)]);
    Ok(())
}
