use crate::format::*;
use crate::position_hash;
use anyhow::{bail, Context, Result};
use cbh::Database;
use rayon::prelude::*;
use shakmaty::{Chess, Position};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

const CHUNK: usize = 100_000;
/// Buckets sorted at once. Each takes about 20 MB while being sorted at full database size.
const SORTERS: usize = 8;

/// Written after every chunk so an interrupted build continues instead of starting over.
#[derive(Default)]
struct Checkpoint {
    source: String,
    next: usize,
    games: usize,
    skipped: usize,
    plies: u64,
    positions: u64,
    starts_len: u64,
    bucket_lens: Vec<u64>,
}

impl Checkpoint {
    fn load(path: &Path, source: &str) -> Option<Checkpoint> {
        let text = fs::read_to_string(path).ok()?;
        let mut lines = text.lines();
        if lines.next()? != source {
            return None; // a different database, size or depth: start again
        }
        let mut n = lines.next()?.split(' ').map(|v| v.parse::<u64>().ok());
        let mut c = Checkpoint {
            source: source.into(),
            next: n.next()?? as usize,
            games: n.next()?? as usize,
            skipped: n.next()?? as usize,
            plies: n.next()??,
            positions: n.next()??,
            starts_len: n.next()??,
            bucket_lens: Vec::new(),
        };
        c.bucket_lens = lines.next()?.split(' ').filter_map(|v| v.parse().ok()).collect();
        (c.bucket_lens.len() == BUCKETS).then_some(c)
    }

    /// Atomic: a crash leaves either the old checkpoint or the new one.
    fn save(&self, path: &Path) -> Result<()> {
        let lens: Vec<String> = self.bucket_lens.iter().map(u64::to_string).collect();
        let tmp = path.with_extension("tmp");
        fs::write(
            &tmp,
            format!(
                "{}\n{} {} {} {} {} {}\n{}\n",
                self.source, self.next, self.games, self.skipped, self.plies, self.positions, self.starts_len, lens.join(" ")
            ),
        )?;
        fs::rename(&tmp, path)?;
        Ok(())
    }
}

/// Opens a file for appending after cutting it back to `len` bytes.
fn resume_file(path: &Path, len: u64, capacity: usize) -> Result<BufWriter<File>> {
    let mut f = OpenOptions::new().write(true).create(true).truncate(false).open(path).with_context(|| format!("cannot open {}", path.display()))?;
    f.set_len(len)?;
    f.seek(SeekFrom::End(0))?;
    Ok(BufWriter::with_capacity(capacity, f))
}

pub struct BuildReport {
    pub games: usize,
    pub skipped: usize,
    pub positions: u64,
    /// Games read, kept or not.
    pub seen: usize,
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

/// Builds the store for `cbh` in `out`, continuing an interrupted build; `meta.txt` marks completion.
pub fn build(cbh_path: &Path, out: &Path, max_ply: u8, limit: Option<usize>, progress: &dyn Fn(&str, usize, usize)) -> Result<BuildReport> {
    let is = |ext: &str| cbh_path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext));
    if is("pgn") || is("zst") {
        let filter = crate::PgnFilter { limit, ..Default::default() };
        return crate::build_pgn(cbh_path, out, max_ply, filter, progress);
    }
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

    let state = out.join("build.state");
    let source = format!("{} records={} max_ply={max_ply}", cbh_path.display(), end);
    let mut cp = Checkpoint::load(&state, &source)
        .unwrap_or_else(|| Checkpoint { source: source.clone(), next: 1, bucket_lens: vec![0; BUCKETS], ..Default::default() });
    let mut games_out = resume_file(&out.join("games.bin"), (cp.games * GAME_RECORD) as u64, 1 << 20)?;
    let mut moves_out = resume_file(&out.join("moves.bin"), cp.plies * 2, 1 << 20)?;
    let mut starts_out = resume_file(&out.join("starts.tsv"), cp.starts_len, 1 << 16)?;
    let mut links_out = resume_file(&out.join("links.bin"), (cp.games * 4) as u64, 1 << 16)?;
    let mut buckets = (0..BUCKETS)
        .map(|b| resume_file(&pos_dir.join(format!("{b:03x}.bin")), cp.bucket_lens[b], 1 << 16))
        .collect::<Result<Vec<_>>>()?;

    for start in (cp.next..end).step_by(CHUNK) {
        let stop = (start + CHUNK).min(end);
        let parsed: Vec<_> = (start..stop).into_par_iter().map(|i| parse(&db, i, max_ply)).collect();
        let mut record_bytes = Vec::with_capacity(CHUNK * GAME_RECORD);
        for (i, p) in (start..stop).zip(parsed) {
            let Some(mut p) = p else {
                cp.skipped += 1;
                continue;
            };
            links_out.write_all(&crate::links::entry(&db, i).to_le_bytes())?;
            p.record.moves_at = cp.plies;
            p.record.write(&mut record_bytes);
            for m in &p.moves {
                moves_out.write_all(&m.to_le_bytes())?;
            }
            if let Some(fen) = &p.fen {
                let line = format!("{}\t{fen}\n", cp.games);
                starts_out.write_all(line.as_bytes())?;
                cp.starts_len += line.len() as u64;
            }
            for &(hash, ply) in &p.hashes {
                let mut e = [0u8; ENTRY];
                e[..8].copy_from_slice(&hash.to_le_bytes());
                e[8..].copy_from_slice(&((cp.games as u32) << 8 | ply as u32).to_le_bytes());
                let b = bucket(hash);
                buckets[b].write_all(&e)?;
                cp.bucket_lens[b] += ENTRY as u64;
            }
            cp.positions += p.hashes.len() as u64;
            cp.plies += p.moves.len() as u64;
            cp.games += 1;
        }
        games_out.write_all(&record_bytes)?;
        games_out.flush()?;
        moves_out.flush()?;
        starts_out.flush()?;
        links_out.flush()?;
        for b in &mut buckets {
            b.flush()?;
        }
        cp.next = stop;
        cp.save(&state)?;
        progress("reading games", stop - 1, end - 1);
    }
    drop((games_out, moves_out, starts_out, links_out, buckets));

    sort_and_finish(out, cp.games, max_ply, cp.positions, progress)?;
    fs::remove_file(&state)?;
    Ok(BuildReport { games: cp.games, skipped: cp.skipped, positions: cp.positions, seen: end - 1 })
}

pub(crate) fn sort_and_finish(out: &Path, games: usize, max_ply: u8, positions: u64, progress: &dyn Fn(&str, usize, usize)) -> Result<()> {
    // sort each bucket in memory; a few at a time to bound memory use
    let ids: Vec<usize> = (0..BUCKETS).collect();
    for (n, group) in ids.chunks(SORTERS).enumerate() {
        group.par_iter().try_for_each(|b| -> Result<()> {
            let path = out.join("pos").join(format!("{b:03x}.bin"));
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
            let tmp = path.with_extension("tmp");
            fs::write(&tmp, sorted)?;
            fs::rename(&tmp, &path)?;
            Ok(())
        })?;
        progress("sorting the index", (n + 1) * SORTERS, BUCKETS);
    }
    fs::write(out.join("meta.txt"), format!("games={games}\nmax_ply={max_ply}\npositions={positions}\n"))?;
    Ok(())
}
