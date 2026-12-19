//! Mining tactics puzzles out of games, fast.
//!
//! A tactic is a position where the best move beats the second-best by a wide margin in win
//! chance and leaves the mover clearly winning. Checking every position at full depth is far
//! too slow, so the search runs in stages, each one only for the positions the one before let
//! through: a shallow two-line search over everything, an optional middle one, then the deep
//! check that decides. Workers each own one engine, take games in a random order and stop as
//! soon as enough puzzles are found. Results go to a SQLite file in batches.

use crate::pgn::PgnGame;
use anyhow::{anyhow, Result};
use engine::{Analysis, Analyzer, Engine, EngineOpts, Score};
use rusqlite::Connection;
use serde::Serialize;
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Move, Position, Role};
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};
use store::Store;

/// The most moves a solver is asked for.
const MAX_MOVES: usize = 4;

/// Win chance 0..1 for the side the score is given for.
fn wc(s: Score) -> f64 { (s.win_chances() + 1.0) / 2.0 }

#[derive(Clone, Debug)]
pub struct Params {
    /// The deep check: best move must beat the second-best by this much win chance.
    pub margin: f64,
    /// ... and leave the mover at least this likely to win.
    pub min_win: f64,
    pub gate_depth: u32,
    /// The shallow check passes when the gap is at least this (looser than `margin`).
    pub gate_gap: f64,
    pub mid_depth: Option<u32>,
    pub final_depth: u32,
    /// Positions before this ply are opening theory and are skipped.
    pub min_ply: usize,
    /// The solver must have at least this many moves in a row with only one good choice.
    pub min_moves: usize,
}

impl Params {
    /// Depths 5, 8 and 12. About 14 puzzles a second on 6 cores; 95 in 100 still hold when
    /// re-checked at depth 18.
    pub fn fast() -> Params {
        Params { margin: 0.3, min_win: 0.65, gate_depth: 5, gate_gap: 0.1, mid_depth: Some(8), final_depth: 12, min_ply: 12, min_moves: 2 }
    }
    /// Depths 5, 10 and 14. About 11 a second; 98 in 100 hold at depth 18.
    pub fn thorough() -> Params {
        Params { mid_depth: Some(10), final_depth: 14, ..Params::fast() }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Puzzle {
    /// Row id in the database; 0 until saved.
    pub id: i64,
    pub fen: String,
    /// The line in UCI: the solver's moves with the replies between them, each of the solver's
    /// the only good one.
    pub solution: Vec<String>,
    /// The position before the opponent's last move, and that move; empty in older puzzles.
    pub prev_fen: String,
    pub prev: String,
    /// "cp 120" or "mate 3", for the side to move.
    pub score: String,
    pub win: f64,
    pub gap: f64,
    pub themes: Vec<String>,
    pub source: String,
    pub game: u32,
    pub ply: u32,
    /// Average rating of the players, 0 if unknown.
    pub rating: u32,
    pub depth: u32,
}

pub struct PuzzleDb(Connection);

impl PuzzleDb {
    pub fn open(path: &Path) -> Result<PuzzleDb> {
        let c = Connection::open(path)?;
        let _ = c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;");
        c.execute_batch(
            "CREATE TABLE IF NOT EXISTS puzzle (
                id INTEGER PRIMARY KEY, key TEXT UNIQUE NOT NULL, fen TEXT NOT NULL, solution TEXT NOT NULL,
                score TEXT NOT NULL, win REAL, gap REAL, themes TEXT, source TEXT, game INTEGER, ply INTEGER,
                rating INTEGER, depth INTEGER, solved INTEGER DEFAULT 0, tries INTEGER DEFAULT 0);
             CREATE INDEX IF NOT EXISTS puzzle_rating ON puzzle(rating);",
        )?;
        // columns added later; the error for one that already exists is expected
        for column in ["prev_fen TEXT", "prev TEXT", "moves INTEGER"] {
            let _ = c.execute(&format!("ALTER TABLE puzzle ADD COLUMN {column}"), []);
        }
        Ok(PuzzleDb(c))
    }

    /// One transaction for the whole batch; positions already stored are skipped. Returns how many were new.
    pub fn insert(&self, batch: &[Puzzle]) -> Result<usize> {
        let tx = self.0.unchecked_transaction()?;
        let mut added = 0;
        {
            let mut st = tx.prepare_cached(
                // a position stored by the older one-move miner is replaced
                "INSERT INTO puzzle (key,fen,solution,score,win,gap,themes,source,game,ply,rating,depth,prev_fen,prev,moves) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)
                 ON CONFLICT(key) DO UPDATE SET solution=excluded.solution, themes=excluded.themes, prev_fen=excluded.prev_fen, prev=excluded.prev, moves=excluded.moves, solved=0
                 WHERE excluded.moves > COALESCE(puzzle.moves, 0)",
            )?;
            for p in batch {
                let key = p.fen.split(' ').take(4).collect::<Vec<_>>().join(" ");
                added += st.execute(rusqlite::params![key, p.fen, p.solution.join(" "), p.score, p.win, p.gap, p.themes.join(" "), p.source, p.game, p.ply, p.rating, p.depth, p.prev_fen, p.prev, (p.solution.len() + 1) / 2])?;
            }
        }
        tx.commit()?;
        Ok(added)
    }

    pub fn count(&self) -> Result<usize> {
        Ok(self.0.query_row("SELECT COUNT(*) FROM puzzle", [], |r| r.get::<_, i64>(0))? as usize)
    }

    fn query(&self, theme: Option<&str>, exclude: &[i64], n: usize) -> Result<Vec<Puzzle>> {
        let like = format!("%{}%", theme.unwrap_or(""));
        let skip = if exclude.is_empty() { String::new() } else { format!(" AND id NOT IN ({})", exclude.iter().map(i64::to_string).collect::<Vec<_>>().join(",")) };
        let mut st = self.0.prepare(&format!(
            // older one-move puzzles are served only when no longer ones are left
            "SELECT id,fen,solution,score,win,gap,themes,source,game,ply,rating,depth,COALESCE(prev_fen,''),COALESCE(prev,'') FROM puzzle WHERE solved=0 AND themes LIKE ?1{skip} ORDER BY COALESCE(moves,0) < 2, RANDOM() LIMIT ?2"
        ))?;
        let rows = st.query_map((like, n as i64), |r| {
            Ok(Puzzle {
                id: r.get(0)?,
                fen: r.get(1)?,
                solution: r.get::<_, String>(2)?.split(' ').map(String::from).collect(),
                score: r.get(3)?,
                win: r.get(4)?,
                gap: r.get(5)?,
                themes: r.get::<_, String>(6)?.split(' ').map(String::from).collect(),
                source: r.get(7)?,
                game: r.get(8)?,
                ply: r.get(9)?,
                rating: r.get(10)?,
                depth: r.get(11)?,
                prev_fen: r.get(12)?,
                prev: r.get(13)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Random unsolved puzzles, optionally of one theme.
    pub fn sample(&self, n: usize, theme: Option<&str>) -> Result<Vec<Puzzle>> { self.query(theme, &[], n) }

    /// One random unsolved puzzle that is not in `exclude`.
    pub fn next(&self, theme: Option<&str>, exclude: &[i64]) -> Result<Option<Puzzle>> {
        Ok(self.query(theme, exclude, 1)?.pop())
    }

    /// (unsolved, solved)
    pub fn counts(&self) -> Result<(usize, usize)> {
        let one = |sql: &str| -> Result<usize> { Ok(self.0.query_row(sql, [], |r| r.get::<_, i64>(0))? as usize) };
        Ok((one("SELECT COUNT(*) FROM puzzle WHERE solved=0")?, one("SELECT COUNT(*) FROM puzzle WHERE solved=1")?))
    }

    pub fn mark(&self, id: i64, solved: bool) -> Result<()> {
        self.0.execute("UPDATE puzzle SET solved = ?2, tries = tries + 1 WHERE id = ?1", (id, solved as i64))?;
        Ok(())
    }
}

/// One game, ready to walk.
pub struct GameLine {
    pub id: u32,
    pub start: Chess,
    pub moves: Vec<Move>,
    pub rating: u16,
}

pub trait Games: Sync {
    fn count(&self) -> usize;
    fn get(&self, i: usize) -> Option<GameLine>;
    fn label(&self) -> &'static str;
}

/// A random sample of games from an index, both players inside an Elo range.
pub struct StoreGames<'a> {
    store: &'a Store,
    ids: Vec<u32>,
}

impl<'a> StoreGames<'a> {
    pub fn sample(store: &'a Store, min_elo: u16, max_elo: u16, take: usize, seed: u64) -> StoreGames<'a> {
        let mut ids: Vec<u32> = (0..store.len() as u32)
            .filter(|&i| {
                let r = store.record(i);
                (min_elo..=max_elo).contains(&r.white_elo) && (min_elo..=max_elo).contains(&r.black_elo) && (30..=250).contains(&r.plies)
            })
            .collect();
        // a partial Fisher-Yates shuffle: only the first `take` places matter
        let (mut x, n) = (seed | 1, ids.len());
        for i in 0..take.min(n) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            ids.swap(i, i + (x % (n - i) as u64) as usize);
        }
        ids.truncate(take.min(n));
        StoreGames { store, ids }
    }
}

impl Games for StoreGames<'_> {
    fn count(&self) -> usize { self.ids.len() }
    fn label(&self) -> &'static str { "index" }
    fn get(&self, i: usize) -> Option<GameLine> {
        let id = *self.ids.get(i)?;
        let r = self.store.record(id);
        let start = self.store.start(id);
        let mut pos = start.clone();
        let mut moves = Vec::with_capacity(r.plies as usize);
        for raw in self.store.moves(id) {
            let m = cbh::to_move(&pos, raw)?;
            pos.play_unchecked(m);
            moves.push(m);
        }
        Some(GameLine { id, start, moves, rating: ((r.white_elo as u32 + r.black_elo as u32) / 2) as u16 })
    }
}

/// Games parsed from PGN text, for mining a player's own games.
pub struct PgnGames<'a>(pub &'a [PgnGame]);

impl Games for PgnGames<'_> {
    fn count(&self) -> usize { self.0.len() }
    fn label(&self) -> &'static str { "pgn" }
    fn get(&self, i: usize) -> Option<GameLine> {
        let g = self.0.get(i)?;
        let elo = |k: &str| g.tag(k).parse::<u32>().unwrap_or(0);
        Some(GameLine { id: i as u32, start: g.start.clone(), moves: g.moves.clone(), rating: ((elo("WhiteElo") + elo("BlackElo")) / 2) as u16 })
    }
}

/// Counters while mining; the `*_ns` fields add up engine time over all workers.
#[derive(Default, Clone, Debug)]
pub struct Stats {
    pub games: u64,
    pub positions: u64,
    pub gate_pass: u64,
    pub mid_pass: u64,
    pub found: u64,
    pub inserted: usize,
    pub secs: f64,
    pub gate_ns: u64,
    pub mid_ns: u64,
    pub final_ns: u64,
}

#[derive(Default)]
struct Live {
    games: AtomicU64,
    positions: AtomicU64,
    gate_pass: AtomicU64,
    mid_pass: AtomicU64,
    found: AtomicU64,
    gate_ns: AtomicU64,
    mid_ns: AtomicU64,
    final_ns: AtomicU64,
}

impl Live {
    fn snapshot(&self, secs: f64, inserted: usize) -> Stats {
        Stats {
            games: self.games.load(Relaxed),
            positions: self.positions.load(Relaxed),
            gate_pass: self.gate_pass.load(Relaxed),
            mid_pass: self.mid_pass.load(Relaxed),
            found: self.found.load(Relaxed),
            inserted,
            secs,
            gate_ns: self.gate_ns.load(Relaxed),
            mid_ns: self.mid_ns.load(Relaxed),
            final_ns: self.final_ns.load(Relaxed),
        }
    }
}

struct Ctx<'a> {
    games: &'a dyn Games,
    path: &'a Path,
    p: &'a Params,
    target: u64,
    stop: &'a AtomicBool,
    next: AtomicUsize,
    live: Live,
    seen: Mutex<HashSet<u64>>,
}

fn material(pos: &Chess, c: Color) -> i32 {
    let b = pos.board();
    [(Role::Pawn, 1), (Role::Knight, 3), (Role::Bishop, 3), (Role::Rook, 5), (Role::Queen, 9)]
        .iter()
        .map(|&(r, v)| b.by_piece(r.of(c)).count() as i32 * v)
        .sum()
}

/// Cheap labels from the engine's line: mate, a sacrifice, material won, a quiet first move.
pub fn themes(pos: &Chess, pv: &[String], score: Score) -> Vec<String> {
    let me = pos.turn();
    let mut out = Vec::new();
    if let Score::Mate(m) = score {
        if m > 0 {
            out.push(format!("mateIn{m}"));
        }
    }
    let mut p = pos.clone();
    let base = material(&p, me) - material(&p, !me);
    let (mut quiet, mut after) = (false, Vec::new());
    for (i, u) in pv.iter().take(4).enumerate() {
        let Some(m) = UciMove::from_ascii(u.as_bytes()).ok().and_then(|u| u.to_move(&p).ok()) else { break };
        let capture = m.is_capture();
        p.play_unchecked(m);
        if i == 0 {
            quiet = !capture && !p.is_check();
        }
        after.push(material(&p, me) - material(&p, !me));
    }
    if after.get(1).is_some_and(|&d| d - base <= -2) {
        out.push("sacrifice".into());
    }
    if after.last().is_some_and(|&d| d - base >= 2) {
        out.push("winsMaterial".into());
    }
    if quiet {
        out.push("quietMove".into());
    }
    if out.is_empty() {
        out.push("tactic".into());
    }
    out
}

/// A first move anyone sees: taking back on the square just captured on, or taking something
/// that is not defended.
fn obvious(pos: &Chess, prev: Option<Move>, m: Move) -> bool {
    if !m.is_capture() {
        return false;
    }
    let recapture = prev.is_some_and(|p| p.is_capture() && p.to() == m.to());
    let board = pos.board();
    recapture || board.attacks_to(m.to(), !pos.turn(), board.occupied()).is_empty()
}

fn parse_move(pos: &Chess, uci: &str) -> Option<Move> {
    UciMove::from_ascii(uci.as_bytes()).ok()?.to_move(pos).ok()
}

/// Follows the engine's line for as long as the solver has only one good move.
fn extend(c: &Ctx, eng: &mut Engine, pos: &Chess, best: &Analysis) -> Result<Vec<String>> {
    let mut line: Vec<String> = best.pv.iter().take(1).cloned().collect();
    let Some(first) = line.first().and_then(|u| parse_move(pos, u)) else { return Ok(Vec::new()) };
    let mut cur = pos.clone();
    cur.play_unchecked(first);
    let mut reply = best.pv.get(1).cloned();
    while line.len() < 2 * MAX_MOVES - 1 {
        let Some((uci, m)) = reply.take().and_then(|u| parse_move(&cur, &u).map(|m| (u, m))) else { break };
        let mut next = cur.clone();
        next.play_unchecked(m);
        if next.is_game_over() {
            break;
        }
        let lines = timed(&c.live.final_ns, || eng.analyze(&next, c.p.final_depth, 2, 0))?;
        let only = next.legal_moves().len() == 1 || stage(&lines, c.p.margin, c.p.min_win).is_some();
        let Some((answer, a)) = lines.first().and_then(|l| l.pv.first()).and_then(|u| parse_move(&next, u).map(|m| (u.clone(), m))).filter(|_| only) else { break };
        line.push(uci);
        line.push(answer);
        cur = next;
        cur.play_unchecked(a);
        reply = lines[0].pv.get(1).cloned();
    }
    Ok(line)
}

/// Win chance of the best line and its lead over the second, if both clear the bar.
fn stage(lines: &[Analysis], gap: f64, min_win: f64) -> Option<(f64, f64)> {
    let (a, b) = (lines.first()?, lines.get(1)?);
    let (w0, w1) = (wc(a.score), wc(b.score));
    (w0 - w1 >= gap && w0 >= min_win).then_some((w0, w0 - w1))
}

fn timed(ns: &AtomicU64, f: impl FnOnce() -> Result<Vec<Analysis>>) -> Result<Vec<Analysis>> {
    let t = Instant::now();
    let r = f();
    ns.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
    r
}

fn probe(c: &Ctx, eng: &mut Engine, pos: &Chess, g: &GameLine, ply: usize, before: Option<&(Chess, Move)>, tx: &mpsc::Sender<Puzzle>) -> Result<()> {
    if pos.legal_moves().len() < 2 || !c.seen.lock().unwrap().insert(store::position_hash(pos)) {
        return Ok(());
    }
    let (p, l) = (c.p, &c.live);
    l.positions.fetch_add(1, Relaxed);
    let lines = timed(&l.gate_ns, || eng.analyze(pos, p.gate_depth, 2, 0))?;
    if stage(&lines, p.gate_gap, p.min_win - 0.10).is_none() {
        return Ok(());
    }
    l.gate_pass.fetch_add(1, Relaxed);
    if let Some(depth) = p.mid_depth {
        let lines = timed(&l.mid_ns, || eng.analyze(pos, depth, 2, 0))?;
        if stage(&lines, p.margin * 2.0 / 3.0, p.min_win - 0.05).is_none() {
            return Ok(());
        }
        l.mid_pass.fetch_add(1, Relaxed);
    }
    let lines = timed(&l.final_ns, || eng.analyze(pos, p.final_depth, 2, 0))?;
    let Some((win, gap)) = stage(&lines, p.margin, p.min_win) else { return Ok(()) };
    let best = &lines[0];
    let Some(first) = best.pv.first().and_then(|u| parse_move(pos, u)) else { return Ok(()) };
    if obvious(pos, before.map(|b| b.1), first) {
        return Ok(());
    }
    let solution = extend(c, eng, pos, best)?;
    if (solution.len() + 1) / 2 < p.min_moves {
        return Ok(());
    }
    l.found.fetch_add(1, Relaxed);
    let (prev_fen, prev) = match before {
        Some((b, m)) => (Fen::from_position(b, EnPassantMode::Legal).to_string(), m.to_uci(CastlingMode::Standard).to_string()),
        None => Default::default(),
    };
    let _ = tx.send(Puzzle {
        id: 0,
        fen: Fen::from_position(pos, EnPassantMode::Legal).to_string(),
        solution,
        prev_fen,
        prev,
        score: match best.score {
            Score::Cp(v) => format!("cp {v}"),
            Score::Mate(m) => format!("mate {m}"),
        },
        win,
        gap,
        themes: themes(pos, &best.pv, best.score),
        source: c.games.label().to_string(),
        game: g.id,
        ply: ply as u32,
        rating: g.rating as u32,
        depth: best.depth,
    });
    Ok(())
}

fn worker(c: &Ctx, tx: mpsc::Sender<Puzzle>) -> Result<()> {
    let mut eng = Engine::spawn(c.path, EngineOpts { threads: 1, hash_mb: 64, low_priority: true })?;
    let done = || c.stop.load(Relaxed) || c.live.found.load(Relaxed) >= c.target;
    while !done() {
        let i = c.next.fetch_add(1, Relaxed);
        if i >= c.games.count() {
            break;
        }
        let Some(g) = c.games.get(i) else { continue };
        c.live.games.fetch_add(1, Relaxed);
        let mut pos = g.start.clone();
        let mut before: Option<(Chess, Move)> = None;
        for (k, m) in g.moves.iter().enumerate() {
            if k >= c.p.min_ply {
                if done() {
                    return Ok(());
                }
                probe(c, &mut eng, &pos, &g, k, before.as_ref(), &tx)?;
            }
            before = Some((pos.clone(), *m));
            pos.play_unchecked(*m);
        }
    }
    Ok(())
}

/// Mines until `target` puzzles are found, the games run out, or `stop` is set. Puzzles are
/// saved as they arrive; `progress` is called about once a second.
pub fn mine(
    games: &dyn Games,
    engine_path: &Path,
    p: &Params,
    workers: usize,
    target: usize,
    stop: &AtomicBool,
    db: &PuzzleDb,
    progress: &(dyn Fn(&Stats) + Sync),
) -> Result<Stats> {
    let ctx = Ctx { games, path: engine_path, p, target: target as u64, stop, next: AtomicUsize::new(0), live: Live::default(), seen: Mutex::new(HashSet::new()) };
    let t0 = Instant::now();
    let (tx, rx) = mpsc::channel::<Puzzle>();
    let (mut inserted, mut batch, mut last) = (0usize, Vec::new(), Instant::now());
    let result = std::thread::scope(|scope| -> Result<()> {
        let c = &ctx;
        let handles: Vec<_> = (0..workers.max(1))
            .map(|_| {
                let tx = tx.clone();
                scope.spawn(move || worker(c, tx))
            })
            .collect();
        drop(tx);
        loop {
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(puzzle) => batch.push(puzzle),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if batch.len() >= 50 || (!batch.is_empty() && last.elapsed() > Duration::from_secs(1)) {
                inserted += db.insert(&std::mem::take(&mut batch))?;
            }
            if last.elapsed() > Duration::from_secs(1) {
                progress(&ctx.live.snapshot(t0.elapsed().as_secs_f64(), inserted));
                last = Instant::now();
            }
        }
        inserted += db.insert(&batch)?;
        for h in handles {
            h.join().map_err(|_| anyhow!("a mining worker crashed"))??;
        }
        Ok(())
    });
    result?;
    Ok(ctx.live.snapshot(t0.elapsed().as_secs_f64(), inserted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use shakmaty::fen::Fen;

    #[test]
    fn mate_in_one_is_labelled() {
        let pos: Chess = "6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1".parse::<Fen>().unwrap().into_position(shakmaty::CastlingMode::Standard).unwrap();
        let t = themes(&pos, &["a1a8".to_string()], Score::Mate(1));
        assert!(t.contains(&"mateIn1".to_string()) && t.contains(&"quietMove".to_string()) == false, "{t:?}");
    }

    #[test]
    fn hanging_pieces_and_recaptures_are_too_easy() {
        let pos: Chess = "4k3/8/8/3r4/8/8/3Q4/4K3 w - - 0 1".parse::<Fen>().unwrap().into_position(shakmaty::CastlingMode::Standard).unwrap();
        let take = parse_move(&pos, "d2d5").unwrap();
        assert!(obvious(&pos, None, take));
        assert!(!obvious(&pos, None, parse_move(&pos, "d2d3").unwrap()));
    }

    #[test]
    fn stages_need_a_clear_lead() {
        let line = |cp| Analysis { score: Score::Cp(cp), depth: 6, pv: vec![] };
        assert!(stage(&[line(400), line(0)], 0.2, 0.6).is_some());
        assert!(stage(&[line(400), line(380)], 0.2, 0.6).is_none()); // second move nearly as good
        assert!(stage(&[line(20), line(-400)], 0.2, 0.6).is_none()); // best move not winning
        assert!(stage(&[line(400)], 0.2, 0.6).is_none()); // only one move
    }

    #[test]
    fn thorough_searches_deeper_than_fast() {
        let (f, t) = (Params::fast(), Params::thorough());
        assert!(t.final_depth > f.final_depth && t.mid_depth > f.mid_depth);
        assert_eq!(t.gate_depth, f.gate_depth);
    }
}
