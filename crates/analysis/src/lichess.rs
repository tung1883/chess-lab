//! The Lichess puzzle database (database.lichess.org, public domain) kept as a SQLite file.

use crate::puzzles::Puzzle;
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, EnPassantMode, Position};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

pub const URL: &str = "https://database.lichess.org/lichess_db_puzzle.csv.zst";
/// Puzzles fewer players liked, or barely tried, are left out.
const MIN_POPULARITY: i32 = 80;
const MIN_PLAYS: u32 = 100;

/// Reads the compressed CSV into `path`, replacing what was there only once all of it is in.
pub fn import(compressed: impl Read, path: &Path, progress: &dyn Fn(usize)) -> Result<usize> {
    let tmp = path.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp);
    let db = Connection::open(&tmp)?;
    db.execute_batch(
        "PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF;
         CREATE TABLE puzzle (id INTEGER PRIMARY KEY, fen TEXT, moves TEXT, rating INTEGER, themes TEXT, rnd INTEGER, solved INTEGER DEFAULT 0, tries INTEGER DEFAULT 0);",
    )?;
    let lines = BufReader::new(zstd::stream::read::Decoder::new(compressed)?).lines();
    let mut count = 0;
    let tx = db.unchecked_transaction()?;
    {
        let mut insert = tx.prepare("INSERT INTO puzzle (fen,moves,rating,themes,rnd) VALUES (?1,?2,?3,?4,?5)")?;
        // PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags
        for (i, line) in lines.enumerate() {
            let line = line.context("the download is damaged or incomplete")?;
            let f: Vec<&str> = line.split(',').collect();
            if i == 0 || f.len() < 8 {
                continue;
            }
            let (Ok(rating), Ok(popularity), Ok(plays)) = (f[3].parse::<u32>(), f[5].parse::<i32>(), f[6].parse::<u32>()) else { continue };
            if popularity < MIN_POPULARITY || plays < MIN_PLAYS {
                continue;
            }
            // a fixed scramble of the line number, so a random pick is an index lookup
            let rnd = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33;
            insert.execute(params![f[1], f[2], rating, f[7], rnd])?;
            count += 1;
            if count % 50_000 == 0 {
                progress(count);
            }
        }
    }
    tx.commit()?;
    db.execute_batch("CREATE INDEX by_rnd ON puzzle(rnd); CREATE INDEX by_rating ON puzzle(rating, rnd);")?;
    drop(db);
    anyhow::ensure!(count > 0, "no puzzles in the download");
    std::fs::rename(&tmp, path)?;
    Ok(count)
}

pub struct LichessDb(Connection);

impl LichessDb {
    pub fn open(path: &Path) -> Result<LichessDb> {
        anyhow::ensure!(path.is_file(), "the Lichess puzzles are not downloaded yet");
        Ok(LichessDb(Connection::open(path)?))
    }

    pub fn count(&self) -> Result<usize> {
        Ok(self.0.query_row("SELECT COUNT(*) FROM puzzle", [], |r| r.get::<_, i64>(0))? as usize)
    }

    /// A random unsolved puzzle in the rating range, of the theme if one is given. `at` picks where
    /// to start looking.
    pub fn next(&self, low: u32, high: u32, theme: Option<&str>, exclude: &[i64], at: u32) -> Result<Option<Puzzle>> {
        let theme = theme.map_or_else(|| "%".to_string(), |t| format!("% {t} %"));
        let skip = exclude.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        let sql = |from: &str| {
            format!(
                "SELECT id,fen,moves,rating,themes FROM puzzle INDEXED BY by_rnd WHERE rnd >= {from} AND rating BETWEEN ?1 AND ?2 AND solved=0
                 AND ' '||themes||' ' LIKE ?3 AND id NOT IN ({skip}) ORDER BY rnd LIMIT 1"
            )
        };
        let read = |r: &rusqlite::Row| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, u32>(3)?, r.get::<_, String>(4)?));
        let start = (at % (1 << 31)).to_string();
        let mut row = self.0.query_row(&sql(&start), params![low, high, theme], read).optional()?;
        if row.is_none() {
            row = self.0.query_row(&sql("0"), params![low, high, theme], read).optional()?;
        }
        row.map(|(id, fen, moves, rating, themes)| puzzle(id, &fen, &moves, rating, &themes)).transpose()
    }

    pub fn mark(&self, id: i64, solved: bool) -> Result<()> {
        self.0.execute("UPDATE puzzle SET solved = ?2, tries = tries + 1 WHERE id = ?1", params![id, solved as i64])?;
        Ok(())
    }
}

/// Lichess gives the position before the opponent's move; the first move of the line is that move.
fn puzzle(id: i64, fen: &str, moves: &str, rating: u32, themes: &str) -> Result<Puzzle> {
    let mut line = moves.split(' ').map(String::from);
    let prev = line.next().context("a puzzle with no moves")?;
    let mut pos: Chess = fen.parse::<Fen>()?.into_position(CastlingMode::Standard)?;
    let m = UciMove::from_ascii(prev.as_bytes())?.to_move(&pos)?;
    pos.play_unchecked(m);
    Ok(Puzzle {
        id,
        fen: Fen::from_position(&pos, EnPassantMode::Legal).to_string(),
        solution: line.collect(),
        prev_fen: fen.into(),
        prev,
        score: String::new(),
        win: 0.0,
        gap: 0.0,
        themes: themes.split(' ').filter(|t| !t.is_empty()).map(String::from).collect(),
        source: "lichess".into(),
        game: 0,
        ply: 0,
        rating,
        depth: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_the_liked_puzzles_and_serves_them() {
        let csv = "PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags\n\
                   a,r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 3 3,g8f6 h5f7,900,80,95,500,mate mateIn1,url,\n\
                   b,r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 3 3,g8f6 h5f7,900,80,10,500,mate,url,\n";
        let packed = zstd::encode_all(csv.as_bytes(), 1).unwrap();
        let path = std::env::temp_dir().join(format!("lichess-test-{}.db", std::process::id()));
        assert_eq!(import(&packed[..], &path, &|_| {}).unwrap(), 1);
        let db = LichessDb::open(&path).unwrap();
        let p = db.next(0, 3000, Some("mateIn1"), &[], 12345).unwrap().unwrap();
        assert_eq!((p.prev.as_str(), p.solution.as_slice()), ("g8f6", &["h5f7".to_string()][..]));
        assert!(db.next(1000, 3000, None, &[], 0).unwrap().is_none());
        drop(db);
        std::fs::remove_file(path).unwrap();
    }
}
