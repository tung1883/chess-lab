//! Builds the store from PGN: a file, plain or zstd-compressed, or the Lichess broadcast database
//! read as it downloads. Only the main line is kept. The name tables are written in the layout the
//! ChessBase ones have, so everything that reads an index works the same.

use crate::build::{sort_and_finish, BuildReport};
use crate::format::*;
use crate::position_hash;
use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use shakmaty::san::San;
use shakmaty::{Chess, Position};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::Path;

/// Games parsed at once.
const BATCH: usize = 20_000;

#[derive(Clone, Copy, Default, Debug)]
pub struct PgnFilter {
    /// Both players at least this; 0 takes everyone.
    pub min_elo: u16,
    /// Lichess's estimate of a game's length, clock + 40 × increment; 0 takes every time control.
    /// Rapid starts at 480.
    pub min_seconds: u32,
    /// Stop after this many games.
    pub limit: Option<usize>,
}

/// What a free first database is made of: tournament games between strong players. (Broadcasts give
/// their time controls in free text, so none is asked for.)
pub const LICHESS_FILTER: PgnFilter = PgnFilter { min_elo: 2200, min_seconds: 0, limit: None };

struct Raw {
    tags: HashMap<String, String>,
    text: String,
}

struct Parsed {
    tags: HashMap<String, String>,
    fen: Option<String>,
    moves: Vec<u16>,
    hashes: Vec<(u64, u8)>,
}

/// Decided from the tags alone, so a game that is not wanted costs almost nothing.
fn wanted(tags: &HashMap<String, String>, f: &PgnFilter) -> bool {
    let tag = |k: &str| tags.get(k).map_or("", String::as_str);
    if !["", "Standard", "From Position", "Chess960"].contains(&tag("Variant")) {
        return false;
    }
    if f.min_elo > 0 && ["WhiteElo", "BlackElo"].iter().any(|k| tag(k).parse::<u16>().unwrap_or(0) < f.min_elo) {
        return false;
    }
    if f.min_seconds > 0 {
        let seconds = tag("TimeControl").split_once('+').and_then(|(a, b)| Some(a.parse::<u32>().ok()? + 40 * b.parse::<u32>().ok()?));
        if seconds.unwrap_or(0) < f.min_seconds || tag("Termination") == "Abandoned" {
            return false;
        }
    }
    true
}

fn parse(raw: Raw, max_ply: u8) -> Option<Parsed> {
    let fen = raw.tags.get("FEN").cloned();
    let mut pos: Chess = match &fen {
        Some(f) => crate::read_fen(f)?,
        None => Chess::default(),
    };
    let mode = pos.castles().mode();
    let (mut moves, mut hashes) = (Vec::new(), Vec::new());
    let (mut comment, mut depth, mut word) = (false, 0u32, String::new());
    // one pass: comments and variations are skipped, each finished word is a move or noise
    for c in raw.text.chars().chain(std::iter::once(' ')) {
        match c {
            '{' => comment = true,
            '}' => comment = false,
            _ if comment => {}
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            c if !c.is_whitespace() => word.push(c),
            _ => {
                let token = word.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').trim_end_matches(['+', '#', '!', '?']);
                let skip = token.is_empty() || token.starts_with('$') || ["-0", "-1", "1/2-1/2", "/2-1/2", "*"].contains(&token);
                if !skip {
                    let san = token.replace("0-0-0", "O-O-O").replace("0-0", "O-O");
                    let Some(m) = San::from_ascii(san.as_bytes()).ok().and_then(|s| s.to_move(&pos).ok()) else { break };
                    moves.push(pack(cbh::from_move(m, mode)));
                    pos.play_unchecked(m);
                    if moves.len() <= max_ply as usize {
                        hashes.push((position_hash(&pos), moves.len() as u8));
                    }
                    if moves.len() == u16::MAX as usize {
                        break;
                    }
                }
                word.clear();
            }
        }
    }
    if moves.is_empty() {
        return None;
    }
    // a repeated position counts once per game, at its first occurrence
    hashes.sort_unstable();
    hashes.dedup_by_key(|e| e.0);
    Some(Parsed { tags: raw.tags, fen, moves, hashes })
}

/// A table of fixed-size records, each name stored once.
struct Names {
    ids: HashMap<(String, String), u32>,
    bytes: Vec<u8>,
    size: usize,
    /// (offset, length) of the two text fields of a record
    fields: [(usize, usize); 2],
}

impl Names {
    fn new(size: usize, fields: [(usize, usize); 2]) -> Names {
        let mut bytes = vec![0; 32];
        bytes[0x18] = 4; // records start after 32 bytes
        Names { ids: HashMap::new(), bytes, size, fields }
    }

    fn id(&mut self, a: &str, b: &str) -> u32 {
        let next = self.ids.len() as u32;
        *self.ids.entry((a.to_string(), b.to_string())).or_insert_with(|| {
            let mut record = vec![0; self.size];
            for ((at, len), text) in self.fields.iter().zip([a, b]) {
                let mut n = text.len().min(*len);
                while !text.is_char_boundary(n) {
                    n -= 1;
                }
                record[*at..*at + n].copy_from_slice(&text.as_bytes()[..n]);
            }
            self.bytes.extend_from_slice(&record);
            next
        })
    }
}

struct Writer {
    games_out: BufWriter<File>,
    moves_out: BufWriter<File>,
    starts_out: BufWriter<File>,
    links_out: BufWriter<File>,
    buckets: Vec<BufWriter<File>>,
    players: Names,
    events: Names,
    games: usize,
    plies: u64,
    positions: u64,
    /// Players, date and moves of the games taken: one relayed twice is kept once.
    taken: HashSet<u64>,
}

impl Writer {
    fn create(out: &Path) -> Result<Writer> {
        let pos = out.join("pos");
        let _ = fs::remove_file(out.join("meta.txt"));
        let _ = fs::remove_file(out.join("build.state"));
        fs::create_dir_all(&pos).with_context(|| format!("cannot create {}", pos.display()))?;
        let open = |p: std::path::PathBuf, size| File::create(&p).map(|f| BufWriter::with_capacity(size, f)).with_context(|| format!("cannot write {}", p.display()));
        Ok(Writer {
            games_out: open(out.join("games.bin"), 1 << 20)?,
            moves_out: open(out.join("moves.bin"), 1 << 20)?,
            starts_out: open(out.join("starts.tsv"), 1 << 16)?,
            links_out: open(out.join("links.bin"), 1 << 16)?,
            buckets: (0..BUCKETS).map(|b| open(pos.join(format!("{b:03x}.bin")), 1 << 16)).collect::<Result<_>>()?,
            players: Names::new(67, [(9, 30), (39, 20)]),
            events: Names::new(99, [(9, 40), (49, 30)]),
            games: 0,
            plies: 0,
            positions: 0,
            taken: HashSet::new(),
        })
    }

    fn add(&mut self, p: Parsed) -> Result<()> {
        let tag = |k: &str| p.tags.get(k).map_or("", String::as_str);
        let mut hasher = DefaultHasher::new();
        (tag("White"), tag("Black"), tag("Date"), &p.moves).hash(&mut hasher);
        if !self.taken.insert(hasher.finish()) {
            return Ok(());
        }
        let player = |names: &mut Names, full: &str| {
            let (last, first) = full.split_once(',').unwrap_or((full, ""));
            names.id(last.trim(), first.trim())
        };
        let date = match tag("UTCDate") {
            "" => tag("Date"),
            d => d,
        };
        let mut parts = date.split('.').map(|v| v.parse::<u16>().unwrap_or(0));
        let (year, month, day) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0) as u8, parts.next().unwrap_or(0) as u8);
        let eco = tag("ECO").as_bytes();
        let eco = match eco {
            [l @ b'A'..=b'E', a, b] if a.is_ascii_digit() && b.is_ascii_digit() => 1 + (l - b'A') as u16 * 100 + (a - b'0') as u16 * 10 + (b - b'0') as u16,
            _ => 0,
        };
        // a web address in Site differs for every game: not a place
        let site = Some(tag("Site")).filter(|s| !s.starts_with("http")).unwrap_or("");
        let record = Record {
            moves_at: self.plies,
            plies: p.moves.len() as u16,
            white: player(&mut self.players, tag("White")),
            black: player(&mut self.players, tag("Black")),
            event: self.events.id(tag("Event"), site),
            year,
            month,
            day,
            result: ["1-0", "1/2-1/2", "0-1"].iter().position(|r| *r == tag("Result")).map_or(3, |i| i as u8),
            white_elo: tag("WhiteElo").parse().unwrap_or(0),
            black_elo: tag("BlackElo").parse().unwrap_or(0),
            eco,
        };
        let mut bytes = Vec::with_capacity(GAME_RECORD);
        record.write(&mut bytes);
        self.games_out.write_all(&bytes)?;
        self.links_out.write_all(&0u32.to_le_bytes())?; // no annotations to link to
        for m in &p.moves {
            self.moves_out.write_all(&m.to_le_bytes())?;
        }
        if let Some(fen) = &p.fen {
            writeln!(self.starts_out, "{}\t{fen}", self.games)?;
        }
        for &(hash, ply) in &p.hashes {
            let mut e = [0u8; ENTRY];
            e[..8].copy_from_slice(&hash.to_le_bytes());
            e[8..].copy_from_slice(&((self.games as u32) << 8 | ply as u32).to_le_bytes());
            self.buckets[bucket(hash)].write_all(&e)?;
        }
        self.positions += p.hashes.len() as u64;
        self.plies += p.moves.len() as u64;
        self.games += 1;
        Ok(())
    }
}

/// Indexes the games of `text` that pass the filter. `progress` gets (stage, done, total); while
/// reading, `done` counts games kept and `total` the limit, or games seen when there is none.
pub fn build_from(text: impl BufRead, out: &Path, max_ply: u8, filter: PgnFilter, progress: &dyn Fn(&str, usize, usize)) -> Result<BuildReport> {
    let mut w = Writer::create(out)?;
    let limit = filter.limit.unwrap_or(MAX_GAMES).min(MAX_GAMES);
    let (mut seen, mut skipped) = (0usize, 0usize);
    let mut batch: Vec<Raw> = Vec::with_capacity(BATCH);
    let mut tags: HashMap<String, String> = HashMap::new();
    let mut movetext = String::new();

    let mut lines = text.split(b'\n');
    loop {
        let line = lines.next().transpose().context("the games could not be read to the end")?;
        let ended = line.is_none();
        let line = line.map(|l| String::from_utf8_lossy(&l).trim().trim_start_matches('\u{feff}').to_string()).unwrap_or_default();
        let tag = line.strip_prefix('[').and_then(|l| l.strip_suffix("\"]")).and_then(|l| l.split_once(" \""));
        // a tag after moves, or the end of the file, closes the game before it
        if (tag.is_some() || ended) && !movetext.trim().is_empty() {
            seen += 1;
            if wanted(&tags, &filter) {
                batch.push(Raw { tags: std::mem::take(&mut tags), text: std::mem::take(&mut movetext) });
            }
            tags.clear();
            movetext.clear();
            // progress also while little passes the filter
            if seen % 100_000 == 0 {
                let kept = w.games + batch.len();
                progress("collecting games", kept, filter.limit.unwrap_or(seen));
            }
        }
        if let Some((key, value)) = tag {
            tags.insert(key.to_string(), value.replace("\\\"", "\""));
        } else if !line.starts_with('%') {
            movetext.push_str(line.split(';').next().unwrap_or(""));
            movetext.push('\n');
        }
        if batch.len() == BATCH || ended || (filter.limit.is_some() && w.games + batch.len() >= limit) {
            let count = batch.len();
            let parsed: Vec<Parsed> = std::mem::take(&mut batch).into_par_iter().filter_map(|r| parse(r, max_ply)).collect();
            skipped += count - parsed.len();
            for p in parsed {
                if w.games >= limit {
                    break;
                }
                w.add(p)?;
            }
            progress("collecting games", w.games, filter.limit.unwrap_or(seen));
        }
        if ended || w.games >= limit {
            break;
        }
    }
    if w.games == 0 {
        bail!("none of the {seen} games passed the filter");
    }
    let Writer { mut games_out, mut moves_out, mut starts_out, mut links_out, buckets, players, events, games, positions, .. } = w;
    for f in [&mut games_out, &mut moves_out, &mut starts_out, &mut links_out] {
        f.flush()?;
    }
    for mut b in buckets {
        b.flush()?;
    }
    fs::write(out.join("players.cbp"), players.bytes)?;
    fs::write(out.join("events.cbt"), events.bytes)?;
    sort_and_finish(out, games, max_ply, positions, progress)?;
    Ok(BuildReport { games, skipped, positions, seen })
}

fn decompress(r: impl Read + 'static) -> Result<Box<dyn BufRead>> {
    Ok(Box::new(BufReader::with_capacity(1 << 20, zstd::stream::read::Decoder::new(r)?)))
}

/// Indexes a `.pgn` or `.pgn.zst` file.
pub fn build_file(path: &Path, out: &Path, max_ply: u8, filter: PgnFilter, progress: &dyn Fn(&str, usize, usize)) -> Result<BuildReport> {
    let file = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let text: Box<dyn BufRead> = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zst")) {
        decompress(file)?
    } else {
        Box::new(BufReader::with_capacity(1 << 20, file))
    };
    build_from(text, out, max_ply, filter, progress)
}

/// Indexes the Lichess broadcast database: over-the-board tournament games, CC BY-SA 4.0, about
/// 800 MB in monthly files, read as they download.
pub fn build_lichess(out: &Path, max_ply: u8, filter: PgnFilter, progress: &dyn Fn(&str, usize, usize)) -> Result<BuildReport> {
    let list = ureq::get("https://database.lichess.org/broadcast/list.txt").set("User-Agent", "chess-lab").call().context("cannot reach database.lichess.org")?.into_string()?;
    let months: Vec<String> = list.lines().filter(|l| l.ends_with(".pgn.zst")).map(str::to_string).collect();
    if months.is_empty() {
        bail!("Lichess lists no broadcast downloads");
    }
    // one stream over the months, newest first
    let text = Months { urls: months.into_iter(), now: None };
    build_from(BufReader::with_capacity(1 << 20, text), out, max_ply, filter, progress)
}

struct Months {
    urls: std::vec::IntoIter<String>,
    now: Option<Box<dyn BufRead>>,
}

impl Read for Months {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if let Some(now) = &mut self.now {
                let n = now.read(buf)?;
                if n > 0 {
                    return Ok(n);
                }
                // the next file must not run on from the last line of this one
                self.now = None;
                buf[0] = b'\n';
                return Ok(1);
            }
            let Some(url) = self.urls.next() else { return Ok(0) };
            let response = ureq::get(&url).set("User-Agent", "chess-lab").call().map_err(std::io::Error::other)?;
            self.now = Some(decompress(response.into_reader()).map_err(std::io::Error::other)?);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PGN: &str = r#"[Event "Rated Rapid game"]
[Site "https://lichess.org/abcd"]
[White "alpha"]
[Black "beta"]
[Result "1-0"]
[UTCDate "2026.11.03"]
[WhiteElo "2300"]
[BlackElo "2250"]
[ECO "C50"]
[TimeControl "600+5"]

1. e4 { [%clk 0:10:00] } 1... e5 { [%clk 0:10:00] } 2. Nf3 Nc6 3. Bc4 Bc5 (3... Nf6 4. d3) 4. O-O Nf6?! 1-0

[Event "Rated Blitz game"]
[White "gamma"]
[Black "delta"]
[Result "0-1"]
[WhiteElo "2500"]
[BlackElo "2500"]
[TimeControl "180+0"]

1. d4 d5 0-1

[Event "Some Open"]
[Site "Hanoi"]
[White "Nguyen, An"]
[Black "Tran, Binh"]
[Date "2025.??.??"]
[Result "1/2-1/2"]

1.d4 d5 2.c4 1/2-1/2
"#;

    fn built(filter: PgnFilter, name: &str) -> (crate::Store, BuildReport) {
        let dir = std::env::temp_dir().join(format!("chess-lab-pgn-{name}-{}", std::process::id()));
        let report = build_from(PGN.as_bytes(), &dir, 60, filter, &|_, _, _| {}).unwrap();
        (crate::Store::open(&dir).unwrap(), report)
    }

    #[test]
    fn reads_games_names_and_positions() {
        let (store, report) = built(PgnFilter::default(), "all");
        assert_eq!((report.games, report.seen), (3, 3));
        let r = store.record(0);
        assert_eq!((store.player(r.white).as_str(), r.white_elo, r.result, r.year, r.month, r.plies), ("alpha", 2300, 0, 2026, 11, 8));
        assert_eq!(cbh::eco_name(r.eco - 1), "C50");
        assert_eq!(store.event(r.event), ("Rated Rapid game".into(), String::new()));
        let r = store.record(2);
        assert_eq!(store.player(r.white), "Nguyen, An");
        assert_eq!(store.event(r.event), ("Some Open".into(), "Hanoi".into()));
        // castling and the comments came through as moves a position can be looked up by
        let mut pos = Chess::default();
        for raw in store.moves(0) {
            let m = cbh::to_move(&pos, raw).expect("legal");
            pos.play_unchecked(m);
        }
        assert_eq!(store.lookup(position_hash(&pos)).len(), 1);
    }

    #[test]
    fn reads_chess960_games() {
        // king on f1, rook on g1: castling short swaps their places, and is legal at once
        let pgn = "[Variant \"Chess960\"]\n[SetUp \"1\"]\n[FEN \"rbbqnkrn/pppppppp/8/8/8/8/PPPPPPPP/RBBQNKRN w KQkq - 0 1\"]\n\n1. O-O O-O 2. d4 d5 *\n";
        let dir = std::env::temp_dir().join(format!("chess-lab-960-{}", std::process::id()));
        build_from(pgn.as_bytes(), &dir, 60, PgnFilter::default(), &|_, _, _| {}).unwrap();
        let store = crate::Store::open(&dir).unwrap();
        let mut pos = store.start(0);
        for raw in store.moves(0) {
            pos.play_unchecked(cbh::to_move(&pos, raw).expect("legal"));
        }
        assert_eq!(store.moves(0).len(), 4);
        assert_eq!(store.lookup(position_hash(&pos)).len(), 1);
    }

    #[test]
    fn keeps_only_what_the_filter_wants() {
        // the unrated over-the-board game is left out
        let (store, report) = built(LICHESS_FILTER, "strong");
        assert_eq!((report.games, store.len()), (2, 2));
        let (_, report) = built(PgnFilter { min_elo: 2200, min_seconds: 480, limit: None }, "slow");
        assert_eq!(report.games, 1);
        let (_, report) = built(PgnFilter { limit: Some(2), ..Default::default() }, "limit");
        assert_eq!(report.games, 2);
    }
}
