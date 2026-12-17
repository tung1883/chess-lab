//! Engine results kept on disk, shared by review, leaks and the explorer.

use anyhow::Result;
use engine::{Analysis, Score};
use rusqlite::{Connection, OptionalExtension};
use shakmaty::fen::Fen;
use shakmaty::{Chess, EnPassantMode};
use std::path::Path;

pub struct Cache(Connection);

/// The FEN without the move counters, so transpositions share a result.
fn key(pos: &Chess) -> String {
    let fen = Fen::from_position(pos, EnPassantMode::Legal).to_string();
    fen.split(' ').take(4).collect::<Vec<_>>().join(" ")
}

fn encode(lines: &[Analysis]) -> String {
    lines
        .iter()
        .map(|a| {
            let (kind, v) = match a.score {
                Score::Cp(c) => ('c', c),
                Score::Mate(m) => ('m', m),
            };
            format!("{kind} {v} {} {}", a.depth, a.pv.join(" "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn decode(text: &str) -> Vec<Analysis> {
    text.lines()
        .filter_map(|l| {
            let mut t = l.split(' ');
            let kind = t.next()?;
            let v: i32 = t.next()?.parse().ok()?;
            let depth = t.next()?.parse().ok()?;
            let pv = t.filter(|s| !s.is_empty()).map(String::from).collect();
            Some(Analysis { score: if kind == "m" { Score::Mate(v) } else { Score::Cp(v) }, depth, pv })
        })
        .collect()
}

impl Cache {
    pub fn open(path: &Path) -> Result<Cache> {
        let c = Connection::open(path)?;
        c.execute_batch("CREATE TABLE IF NOT EXISTS eval (pos TEXT, depth INTEGER, lines INTEGER, result TEXT, PRIMARY KEY (pos, depth, lines))")?;
        Ok(Cache(c))
    }

    pub fn memory() -> Result<Cache> { Cache::open(Path::new(":memory:")) }

    /// Cached results where present, engines for the rest.
    pub fn analyze(
        &self,
        engine_path: &Path,
        positions: &[Chess],
        depth: u32,
        lines: u32,
        workers: usize,
        progress: &(dyn Fn(usize, usize) + Sync),
    ) -> Result<Vec<Vec<Analysis>>> {
        let mut out: Vec<Option<Vec<Analysis>>> = Vec::with_capacity(positions.len());
        let mut select = self.0.prepare("SELECT result FROM eval WHERE pos=?1 AND depth=?2 AND lines=?3")?;
        for p in positions {
            let hit: Option<String> = select.query_row((key(p), depth, lines), |r| r.get(0)).optional()?;
            out.push(hit.map(|t| decode(&t)));
        }
        let missing: Vec<usize> = (0..positions.len()).filter(|&i| out[i].is_none()).collect();
        let todo: Vec<Chess> = missing.iter().map(|&i| positions[i].clone()).collect();
        let total = todo.len();
        if total > 0 {
            let fresh = engine::analyze_all(engine_path, &todo, depth, lines, workers, &|n| progress(n, total))?;
            for (&i, result) in missing.iter().zip(fresh) {
                self.0.execute("INSERT OR REPLACE INTO eval VALUES (?1,?2,?3,?4)", (key(&positions[i]), depth, lines, encode(&result)))?;
                out[i] = Some(result);
            }
        }
        Ok(out.into_iter().map(Option::unwrap_or_default).collect())
    }
}
