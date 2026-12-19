//! Which database record each game of the index came from, for reading its annotations.
//! `links.bin` holds one u32 per game: the record number, with the top bit set when it has notes.

use crate::Store;
use anyhow::{bail, Context, Result};
use cbh::Database;
use rayon::prelude::*;
use std::fs;
use std::path::Path;

pub const ANNOTATED: u32 = 1 << 31;
const CHUNK: usize = 100_000;

pub fn entry(db: &Database, record: usize) -> u32 {
    record as u32 | if db.header(record).annotation_offset() != 0 { ANNOTATED } else { 0 }
}

/// Writes `links.bin` for an index built without one. It reads the database again the way the
/// build did, so the games come out in the same order.
pub fn link(cbh: &Path, dir: &Path, progress: &dyn Fn(&str, usize, usize)) -> Result<()> {
    let db = Database::open(cbh)?;
    let store = Store::open(dir)?;
    let mut links: Vec<u32> = Vec::with_capacity(store.len());
    for start in (1..db.len()).step_by(CHUNK) {
        let stop = (start + CHUNK).min(db.len());
        let found: Vec<u32> = (start..stop).into_par_iter().filter(|&i| db.game(db.header(i)).is_ok()).map(|i| entry(&db, i)).collect();
        links.extend(found);
        progress("linking annotations", stop - 1, db.len() - 1);
        if links.len() >= store.len() {
            break;
        }
    }
    links.truncate(store.len());
    let matches = |g: usize| {
        let (r, h) = (store.record(g as u32), db.header((links[g] & !ANNOTATED) as usize));
        r.white == h.white_id() && r.black == h.black_id() && r.event == h.tournament_id()
    };
    if links.len() != store.len() || !(0..links.len()).step_by((links.len() / 10_000).max(1)).all(matches) {
        bail!("the database no longer matches the index: build the index again");
    }
    let bytes: Vec<u8> = links.iter().flat_map(|v| v.to_le_bytes()).collect();
    let tmp = dir.join("links.tmp");
    fs::write(&tmp, bytes).context("cannot write links.bin")?;
    fs::rename(&tmp, dir.join("links.bin"))?;
    Ok(())
}
