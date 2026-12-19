use crate::format::*;
use crate::links::ANNOTATED;
use crate::position_hash;
use anyhow::{anyhow, bail, Context, Result};
use cbh::{player_name, tournament, RawMove};
use memmap2::Mmap;
use rayon::prelude::*;
use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub struct Store {
    dir: PathBuf,
    games: Mmap,
    moves: Mmap,
    players: Vec<u8>,
    events: Vec<u8>,
    starts: HashMap<u32, String>,
    buckets: Vec<OnceLock<Option<Mmap>>>,
    links: OnceLock<Option<Mmap>>,
    pub max_ply: u8,
}

/// A game reaching a position, after `ply` half-moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub game: u32,
    pub ply: u8,
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    /// Both players at least this rated (0 = no limit).
    pub min_elo: u16,
    pub years: Option<(u16, u16)>,
    /// Case-insensitive part of either player's name.
    pub player: Option<String>,
    /// 0 white wins, 1 draw, 2 black wins.
    pub result: Option<u8>,
}

/// What the Database screen searches by; empty strings and `None` mean anything.
#[derive(Clone, Debug, Default)]
pub struct GameFilter {
    pub player: String,
    pub event: String,
    /// An ECO code or the start of one.
    pub eco: String,
    pub years: Option<(u16, u16)>,
    pub min_elo: u16,
    pub result: Option<u8>,
    pub annotated: bool,
}

#[derive(Clone, Debug)]
pub struct MoveStat {
    pub mv: RawMove,
    /// white wins, draws, black wins, unknown
    pub results: [u64; 4],
}

impl MoveStat {
    pub fn games(&self) -> u64 { self.results.iter().sum() }
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub games: u64,
    pub results: [u64; 4],
    /// Next moves, most played first.
    pub moves: Vec<MoveStat>,
    /// The matching games.
    pub hits: Vec<Hit>,
}

fn map(path: &Path) -> Result<Option<Mmap>> {
    let f = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    if f.metadata()?.len() == 0 {
        return Ok(None);
    }
    // SAFETY: index files are written once, then only read.
    Ok(Some(unsafe { Mmap::map(&f)? }))
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store> {
        let meta = fs::read_to_string(dir.join("meta.txt")).map_err(|_| anyhow!("{} has no finished index", dir.display()))?;
        let max_ply = meta.lines().find_map(|l| l.strip_prefix("max_ply=")).and_then(|v| v.parse().ok()).context("meta.txt lacks max_ply")?;
        let starts = fs::read_to_string(dir.join("starts.tsv"))?
            .lines()
            .filter_map(|l| l.split_once('\t').and_then(|(g, f)| Some((g.parse().ok()?, f.to_string()))))
            .collect();
        let Some(games) = map(&dir.join("games.bin"))? else { bail!("the index holds no games") };
        let Some(moves) = map(&dir.join("moves.bin"))? else { bail!("the index holds no moves") };
        Ok(Store {
            dir: dir.to_path_buf(),
            games,
            moves,
            players: fs::read(dir.join("players.cbp"))?,
            events: fs::read(dir.join("events.cbt"))?,
            starts,
            buckets: (0..BUCKETS).map(|_| OnceLock::new()).collect(),
            links: OnceLock::new(),
            max_ply,
        })
    }

    pub fn len(&self) -> usize { self.games.len() / GAME_RECORD }

    pub fn is_empty(&self) -> bool { self.len() == 0 }

    pub fn record(&self, game: u32) -> Record {
        let at = game as usize * GAME_RECORD;
        Record::read(&self.games[at..at + GAME_RECORD])
    }

    fn move_at(&self, r: &Record, ply: u16) -> Option<u16> {
        if ply >= r.plies {
            return None;
        }
        let at = (r.moves_at + ply as u64) as usize * 2;
        Some(u16::from_le_bytes([self.moves[at], self.moves[at + 1]]))
    }

    /// The main line.
    pub fn moves(&self, game: u32) -> Vec<RawMove> {
        let r = self.record(game);
        (0..r.plies).filter_map(|p| self.move_at(&r, p)).map(unpack).collect()
    }

    pub fn start(&self, game: u32) -> Chess {
        self.starts
            .get(&game)
            .and_then(|f| Fen::from_ascii(f.as_bytes()).ok())
            .and_then(|f| f.into_position(CastlingMode::Standard).ok())
            .unwrap_or_default()
    }

    pub fn start_fen(&self, game: u32) -> Option<&str> { self.starts.get(&game).map(String::as_str) }

    fn links(&self) -> Option<&[u8]> {
        self.links.get_or_init(|| map(&self.dir.join("links.bin")).ok().flatten().filter(|m| m.len() == self.len() * 4)).as_deref()
    }

    pub fn has_links(&self) -> bool { self.links().is_some() }

    /// The database record a game came from, and whether it has notes.
    pub fn link_of(&self, game: u32) -> Option<(usize, bool)> {
        let at = game as usize * 4;
        let v = u32::from_le_bytes(self.links()?.get(at..at + 4)?.try_into().ok()?);
        Some(((v & !ANNOTATED) as usize, v & ANNOTATED != 0))
    }

    /// Games passing the filter, strongest first; with `pos`, only those reaching it, at the ply
    /// where they do.
    pub fn search(&self, pos: Option<&Chess>, filter: &GameFilter) -> Vec<Hit> {
        let players = (!filter.player.is_empty()).then(|| self.players_matching(&filter.player));
        let event = filter.event.to_lowercase();
        // "C6" means C60 to C69
        let eco = filter.eco.to_ascii_uppercase();
        let keep = |game: u32| {
            let r = self.record(game);
            (filter.min_elo == 0 || r.white_elo.min(r.black_elo) >= filter.min_elo)
                && filter.years.is_none_or(|(a, b)| (a..=b).contains(&r.year))
                && filter.result.is_none_or(|x| x == r.result)
                && players.as_ref().is_none_or(|p| p.contains(&r.white) || p.contains(&r.black))
                && (eco.is_empty() || r.eco > 0 && cbh::eco_name(r.eco - 1).starts_with(&eco))
                && (!filter.annotated || self.link_of(game).is_some_and(|l| l.1))
                && (event.is_empty() || self.event(r.event).0.to_lowercase().contains(&event))
        };
        let mut hits: Vec<Hit> = match pos {
            Some(p) if *p != Chess::default() => self.lookup(position_hash(p)).into_par_iter().filter(|h| keep(h.game)).collect(),
            _ => (0..self.len() as u32).into_par_iter().filter(|&g| keep(g)).map(|game| Hit { game, ply: 0 }).collect(),
        };
        hits.par_sort_unstable_by_key(|h| {
            let r = self.record(h.game);
            std::cmp::Reverse((r.white_elo as u32 + r.black_elo as u32, r.year, h.game))
        });
        hits
    }

    pub fn player(&self, id: u32) -> String { player_name(&self.players, id) }

    pub fn event(&self, id: u32) -> (String, String) { tournament(&self.events, id) }

    fn bucket(&self, b: usize) -> &[u8] {
        self.buckets[b]
            .get_or_init(|| map(&self.dir.join("pos").join(format!("{b:03x}.bin"))).ok().flatten())
            .as_deref()
            .unwrap_or(&[])
    }

    /// Every game reaching the position with this hash, in game order.
    pub fn lookup(&self, hash: u64) -> Vec<Hit> {
        let data = self.bucket(bucket(hash));
        let n = data.len() / ENTRY;
        let key = |i: usize| u64::from_le_bytes(data[i * ENTRY..i * ENTRY + 8].try_into().unwrap());
        let bound = |above: bool| {
            let (mut lo, mut hi) = (0, n);
            while lo < hi {
                let mid = (lo + hi) / 2;
                if key(mid) < hash || (above && key(mid) == hash) {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            lo
        };
        data[bound(false) * ENTRY..bound(true) * ENTRY]
            .chunks_exact(ENTRY)
            .map(|e| {
                let v = u32::from_le_bytes(e[8..].try_into().unwrap());
                Hit { game: v >> 8, ply: v as u8 }
            })
            .collect()
    }

    /// Player ids whose name contains `needle`.
    fn players_matching(&self, needle: &str) -> HashSet<u32> {
        let needle = needle.to_lowercase();
        let count = self.players.len() / 67;
        (0..count as u32).filter(|&id| self.player(id).to_lowercase().contains(&needle)).collect()
    }

    /// Games at `pos` passing the filter, with the results of each next move. The start position
    /// is not in the index: it matches every game that starts normally.
    pub fn query(&self, pos: &Chess, filter: &Filter) -> Stats {
        let all: Vec<Hit> = if *pos == Chess::default() {
            (0..self.len() as u32).filter(|g| !self.starts.contains_key(g)).map(|game| Hit { game, ply: 0 }).collect()
        } else {
            self.lookup(position_hash(pos))
        };
        let players = filter.player.as_deref().map(|p| self.players_matching(p));
        let keep = |r: &Record| {
            (filter.min_elo == 0 || r.white_elo.min(r.black_elo) >= filter.min_elo)
                && filter.years.is_none_or(|(a, b)| (a..=b).contains(&r.year))
                && filter.result.is_none_or(|x| x == r.result)
                && players.as_ref().is_none_or(|p| p.contains(&r.white) || p.contains(&r.black))
        };
        type Acc = (Vec<Hit>, [u64; 4], HashMap<u16, [u64; 4]>);
        let (hits, results, moves) = all
            .par_iter()
            .fold(Acc::default, |mut acc, &hit| {
                let r = self.record(hit.game);
                if keep(&r) {
                    let result = r.result.min(3) as usize;
                    acc.0.push(hit);
                    acc.1[result] += 1;
                    if let Some(m) = self.move_at(&r, hit.ply as u16) {
                        acc.2.entry(m).or_default()[result] += 1;
                    }
                }
                acc
            })
            .reduce(Acc::default, |mut a, b| {
                a.0.extend(b.0);
                for i in 0..4 {
                    a.1[i] += b.1[i];
                }
                for (m, r) in b.2 {
                    let e = a.2.entry(m).or_default();
                    for i in 0..4 {
                        e[i] += r[i];
                    }
                }
                a
            });
        let mut moves: Vec<MoveStat> = moves.into_iter().map(|(m, results)| MoveStat { mv: unpack(m), results }).collect();
        moves.sort_by(|a, b| b.games().cmp(&a.games()));
        Stats { games: hits.len() as u64, results, moves, hits }
    }
}
