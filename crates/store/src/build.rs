use crate::format::*;
use crate::position_hash;
use anyhow::{bail, Context, Result};
use cbh::Database;
use rayon::prelude::*;
use shakmaty::{Chess, Position};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

const CHUNK: usize = 100_000;

pub struct BuildReport {
    pub games: usize,
    pub skipped: usize,
    pub positions: u64,
}

struct Parsed {
    record: Record,
    moves: Vec<u16>,
    fen: Option<String>,
    hashes: Vec<(u64, u8)>,
}

fn parse(db: &Database, i: usize, max_ply: u8) -> Option<Parsed> {
    let h = db.header(i);
    let game = db.game(h).ok()?;
    let mut pos: Chess = game.start.clone();
    let mut moves = Vec::new();
    let mut hashes: Vec<(u64, u8)> = Vec::new();
    // positions are indexed until the first null or illegal move; all moves are stored
    let mut indexing = true;
    for (ply, raw) in game.tree.mainline().enumerate().take(u16::MAX as usize) {
        if indexing && ply < max_ply as usize {
            match cbh::to_move(&pos, raw) {
                Some(m) => {
                    pos.play_unchecked(m);
                    hashes.push((position_hash(&pos), ply as u8 + 1));
                }
                None => indexing = false,
            }
        }
        moves.push(pack(raw));
    }
    // a repeated position counts once per game, at its first occurrence
    hashes.sort_unstable();
    hashes.dedup_by_key(|e| e.0);
    let (year, month, day) = h.date();
    let record = Record {
        moves_at: 0,
        plies: moves.len() as u16,
        white: h.white_id(),
        black: h.black_id(),
        event: h.tournament_id(),
        year,
        month,
        day,
        result: h.result() as u8,
        white_elo: h.white_elo(),
        black_elo: h.black_elo(),
        eco: h.eco().map_or(0, |e| e + 1),
    };
    Some(Parsed { record, moves, fen: game.fen, hashes })
}

/// Builds the store for `cbh` in `out`. Rebuilds from scratch; `meta.txt` marks completion.
pub fn build(cbh_path: &Path, out: &Path, max_ply: u8, limit: Option<usize>, progress: &dyn Fn(&str, usize, usize)) -> Result<BuildReport> {
    let db = Database::open(cbh_path)?;
    let end = limit.map_or(db.len(), |n| (n + 1).min(db.len()));
    if end > MAX_GAMES {
        bail!("more than {MAX_GAMES} records are not supported");
    }
    let pos_dir = out.join("pos");
    let _ = fs::remove_file(out.join("meta.txt"));
    fs::create_dir_all(&pos_dir).with_context(|| format!("cannot create {}", pos_dir.display()))?;
    fs::copy(cbh_path.with_extension("cbp"), out.join("players.cbp"))?;
    fs::copy(cbh_path.with_extension("cbt"), out.join("events.cbt"))?;

    let create = |name: &str| -> Result<BufWriter<File>> { Ok(BufWriter::with_capacity(1 << 20, File::create(out.join(name))?)) };
    let (mut games_out, mut moves_out, mut starts_out) = (create("games.bin")?, create("moves.bin")?, create("starts.tsv")?);
    let mut buckets = (0..BUCKETS)
        .map(|b| Ok(BufWriter::with_capacity(1 << 16, File::create(pos_dir.join(format!("{b:03x}.bin")))?)))
        .collect::<Result<Vec<_>>>()?;

    let (mut games, mut skipped, mut plies, mut positions) = (0usize, 0usize, 0u64, 0u64);
    for start in (1..end).step_by(CHUNK) {
        let stop = (start + CHUNK).min(end);
        let parsed: Vec<_> = (start..stop).into_par_iter().map(|i| parse(&db, i, max_ply)).collect();
        let mut record_bytes = Vec::with_capacity(CHUNK * GAME_RECORD);
        for p in parsed {
            let Some(mut p) = p else {
                skipped += 1;
                continue;
            };
            p.record.moves_at = plies;
            p.record.write(&mut record_bytes);
            for m in &p.moves {
                moves_out.write_all(&m.to_le_bytes())?;
            }
            if let Some(fen) = &p.fen {
                writeln!(starts_out, "{games}\t{fen}")?;
            }
            for &(hash, ply) in &p.hashes {
                let mut e = [0u8; ENTRY];
                e[..8].copy_from_slice(&hash.to_le_bytes());
                e[8..].copy_from_slice(&((games as u32) << 8 | ply as u32).to_le_bytes());
                buckets[bucket(hash)].write_all(&e)?;
            }
            positions += p.hashes.len() as u64;
            plies += p.moves.len() as u64;
            games += 1;
        }
        games_out.write_all(&record_bytes)?;
        progress("reading games", stop - 1, end - 1);
    }
    games_out.flush()?;
    moves_out.flush()?;
    starts_out.flush()?;
    for mut b in buckets {
        b.flush()?;
    }

    // sort each bucket in memory; a few at a time to bound memory use
    let ids: Vec<usize> = (0..BUCKETS).collect();
    for (n, group) in ids.chunks(32).enumerate() {
        group.par_iter().try_for_each(|b| -> Result<()> {
            let path = pos_dir.join(format!("{b:03x}.bin"));
            let data = fs::read(&path)?;
            let mut entries: Vec<(u64, u32)> = data
                .chunks_exact(ENTRY)
                .map(|e| (u64::from_le_bytes(e[..8].try_into().unwrap()), u32::from_le_bytes(e[8..].try_into().unwrap())))
                .collect();
            entries.sort_unstable();
            let mut sorted = Vec::with_capacity(data.len());
            for (h, g) in entries {
                sorted.extend_from_slice(&h.to_le_bytes());
                sorted.extend_from_slice(&g.to_le_bytes());
            }
            fs::write(&path, sorted)?;
            Ok(())
        })?;
        progress("sorting the index", (n + 1) * 32, BUCKETS);
    }
    fs::write(out.join("meta.txt"), format!("games={games}\nmax_ply={max_ply}\npositions={positions}\n"))?;
    Ok(BuildReport { games, skipped, positions })
}
