//! Structure-first plans: classify each game by its pawn structure at move 12, then report
//! where the pieces usually went, from the position being looked at.

use crate::plans::Sample;
use serde::Serialize;
use shakmaty::{Board, Chess, Color, Move, Position, Role, Square};
use std::collections::{BTreeMap, HashMap};

/// Half-moves from the start of the game at which the structure is read (move 12).
pub const AT_PLY: usize = 24;
/// Deeper than this there is too little left to group.
pub const MAX_START_PLY: usize = 19;
const SHOWN: usize = 8;
/// A piece or pawn route is listed when this share of the group plays it.
const TYPICAL: f64 = 0.40;
const ROUTES: usize = 6;
/// Smaller groups are too noisy to describe.
const MIN_GROUP: usize = 25;

#[derive(Clone, Debug, Serialize)]
pub struct Route {
    pub from: u8,
    pub to: u8,
    pub text: String,
    pub pct: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct Group {
    pub name: String,
    pub games: usize,
    pub pct: u8,
    pub white_score: f32,
    /// Half-width of the 95% interval around the score, from the number of games.
    pub margin: f32,
    pub white: Vec<Route>,
    pub black: Vec<Route>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Structures {
    pub games: usize,
    pub groups: Vec<Group>,
    /// Share of games in structures not listed.
    pub other_pct: u8,
}

/// Pawns of one side as a set of squares.
struct Pawns(Vec<String>);

impl Pawns {
    fn of(board: &Board, color: Color) -> Pawns {
        let squares = (board.pawns() & board.by_color(color)).into_iter();
        Pawns(squares.map(|s| s.to_string()).collect())
    }
    /// All of these squares hold a pawn.
    fn on(&self, squares: &str) -> bool {
        squares.split(' ').all(|s| self.0.iter().any(|p| p == s))
    }
    /// No pawn left on this file.
    fn open(&self, file: char) -> bool {
        !self.0.iter().any(|p| p.starts_with(file))
    }
}

/// The structure's usual name. Rules run from specific to general and end in broad families.
pub fn name(board: &Board) -> String {
    let w = Pawns::of(board, Color::White);
    let b = Pawns::of(board, Color::Black);
    let known = |n: &str| n.to_string();

    // Sicilian family: White has traded the d-pawn for Black's c-pawn
    if w.open('d') && b.open('c') && w.on("e4") {
        if w.on("c4") {
            return known("Maroczy bind");
        }
        if b.on("d6 e5") {
            return known("Open Sicilian, ...e5");
        }
        if b.on("d6 e6") {
            return known("Open Sicilian, ...d6 and ...e6");
        }
        if b.on("d6 g6") {
            return known("Open Sicilian, Dragon type");
        }
        if b.on("e6") {
            return known("Open Sicilian, ...e6 without ...d6");
        }
        return known("Open Sicilian, other");
    }
    if w.on("c4 e4") && w.open('d') && b.on("a6 b6 d6 e6") {
        return known("Hedgehog");
    }
    if w.on("c4 e4") && w.open('d') && b.open('d') {
        return known("Maroczy bind");
    }
    // closed centres
    if w.on("d5 e4") && b.on("d6 e5") {
        return known("King's Indian, closed centre");
    }
    if w.on("d5") && b.on("c5 d6 e5") {
        return known("Czech Benoni");
    }
    if w.on("d5") && b.on("c5 d6") && !b.on("e5") {
        return known("Benoni");
    }
    if w.on("d4 e5") && b.on("d5 e6") {
        return known("French, advance chain");
    }
    if w.on("d4 f4 e3") {
        return known("Stonewall (White)");
    }
    if b.on("d5 f5 e6") {
        return known("Stonewall or Dutch (Black)");
    }
    // queen's pawn openings
    if w.on("d4") && b.on("d5") {
        if w.open('c') && b.open('e') && b.on("c6") {
            return known("Carlsbad (Queen's Gambit exchange)");
        }
        if w.open('e') && b.open('c') && b.on("e6") {
            return known("Carlsbad, colours reversed");
        }
        if b.on("c6 e6") {
            return known("Semi-Slav triangle");
        }
        if b.on("c6") {
            return known("Slav");
        }
        if w.on("c4") && b.on("e6") {
            return known("Queen's Gambit Declined centre");
        }
        if w.on("e3") && b.on("e6") {
            return known("Symmetrical d4 d5, e3 e6");
        }
    }
    // one isolated or two hanging centre pawns
    for (own, other, side) in [(&w, &b, "White"), (&b, &w, "Black")] {
        let d = if side == "White" { "d4" } else { "d5" };
        let c = if side == "White" { "c4" } else { "c5" };
        if own.on(d) && own.open('c') && own.open('e') {
            return format!("Isolated queen's pawn ({side})");
        }
        if own.on(&format!("{c} {d}")) && own.open('b') && own.open('e') && other.open('c') {
            return format!("Hanging pawns ({side})");
        }
    }
    if w.on("d4 e4") && b.on("d6 g6") && b.open('c') == false && !b.on("e5") {
        return known("Pirc / King's Indian, ...e5 or ...c5 to come");
    }
    if w.on("d4 e4") && b.on("d6 e5") {
        return known("Big centre v ...d6 ...e5");
    }
    if w.on("d4 e4") && b.open('d') && b.on("g6") {
        return known("Grunfeld centre");
    }
    if w.on("d4 e4") && b.on("c6 e6") {
        return known("Caro-Kann / French exchange type");
    }
    // open games
    if w.on("e4") && b.on("e5") {
        return known(if w.on("d4") {
            "e4 e5 with d4, tension"
        } else if w.on("d3") {
            "Closed e4 e5 (d3)"
        } else {
            "Open e4 e5"
        });
    }
    if w.on("e4") && b.on("d5 e6") {
        return known("French");
    }
    // flank openings
    if w.on("c4") && b.on("e5") && !w.on("d4") {
        return known("Reversed Sicilian (c4 v e5)");
    }
    if w.on("c4") && b.on("c5") && !w.on("d4") {
        return known("Symmetrical English");
    }
    if w.on("d4 c4") && b.on("d6 g6") {
        return known("King's Indian, centre not yet fixed");
    }
    if w.on("d4 c4") && b.on("b6 e6") {
        return known("Queen's Indian / Nimzo centre");
    }
    // broad families by the d and e pawns, so that nothing splinters into one-off layouts
    let family = if w.on("d4 e4") {
        "White's big centre (d4 e4), other"
    } else if w.on("d4") && b.on("d5") {
        "d4 v d5, other"
    } else if w.on("d4") {
        if b.on("d6") {
            "d4 v ...d6, other"
        } else if b.on("e6") {
            "d4 v ...e6 (Indian defences)"
        } else if b.on("e5") {
            "d4 v ...e5"
        } else {
            "d4, Black's centre pawns traded or held back"
        }
    } else if w.on("e4") {
        if b.on("e6") {
            "e4 v ...e6, other"
        } else if b.on("d6") {
            "e4 v ...d6, other"
        } else if b.on("d5") {
            "e4 v ...d5, other"
        } else {
            "e4, Black's centre pawns traded or held back"
        }
    } else if w.on("d5") || w.on("e5") {
        "White's centre pawn advanced"
    } else if w.open('d') || w.open('e') {
        "White's centre pawns traded"
    } else {
        "Restrained centre (d3 / e3)"
    };
    family.to_string()
}

struct Game {
    structure: String,
    result: u8,
    /// (side, from, to) of every piece that ended somewhere else than it stands now
    routes: Vec<(usize, u8, u8, Role)>,
}

fn follow(start: &Chess, sample: &Sample, plies: usize) -> Option<Game> {
    if sample.moves.len() < plies {
        return None;
    }
    let mut pos = start.clone();
    // where each piece now on the board came from
    let mut origin: HashMap<Square, Square> = start.board().occupied().into_iter().map(|s| (s, s)).collect();
    for &m in sample.moves.iter().take(plies) {
        match m {
            Move::Normal { from, to, .. } => {
                if let Some(o) = origin.remove(&from) {
                    origin.insert(to, o);
                }
            }
            Move::EnPassant { from, to } => {
                origin.remove(&Square::from_coords(to.file(), from.rank()));
                if let Some(o) = origin.remove(&from) {
                    origin.insert(to, o);
                }
            }
            Move::Castle { king, rook } => {
                let rank = king.rank();
                let short = rook.file() > king.file();
                let (kf, rf) = if short { (shakmaty::File::G, shakmaty::File::F) } else { (shakmaty::File::C, shakmaty::File::D) };
                let (k, r) = (origin.remove(&king), origin.remove(&rook));
                if let Some(o) = k {
                    origin.insert(Square::from_coords(kf, rank), o);
                }
                if let Some(o) = r {
                    origin.insert(Square::from_coords(rf, rank), o);
                }
            }
            Move::Put { .. } => {}
        }
        if !pos.is_legal(m) {
            return None;
        }
        pos.play_unchecked(m);
    }
    let board = pos.board();
    let routes = origin
        .into_iter()
        .filter(|(now, was)| now != was)
        .filter_map(|(now, was)| {
            let p = board.piece_at(now)?;
            Some((usize::from(!p.color.is_white()), was as u8, now as u8, p.role))
        })
        .collect();
    Some(Game { structure: name(board), result: sample.result, routes })
}

fn routes(games: &[&Game], side: usize) -> Vec<Route> {
    let mut count: BTreeMap<(u8, u8), (usize, Role)> = BTreeMap::new();
    for g in games {
        for &(s, from, to, role) in &g.routes {
            if s == side {
                count.entry((from, to)).or_insert((0, role)).0 += 1;
            }
        }
    }
    let mut common: Vec<_> = count.into_iter().filter(|(_, (n, _))| *n as f64 >= TYPICAL * games.len() as f64).collect();
    common.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(a.0.cmp(&b.0)));
    common
        .into_iter()
        .take(ROUTES)
        .map(|((from, to), (n, role))| {
            let target = Square::new(to as u32);
            let castled = role == Role::King && (from as i32 - to as i32).abs() == 2;
            let text = match role {
                Role::Pawn if Square::new(from as u32).file() != target.file() => format!("{}x{target}", Square::new(from as u32).file().char()),
                Role::Pawn => target.to_string(),
                _ if castled => if to > from { "O-O".into() } else { "O-O-O".into() },
                r => format!("{}{target}", r.upper_char()),
            };
            Route { from, to, text, pct: (100.0 * n as f64 / games.len() as f64).round() as u8 }
        })
        .collect()
}

/// Every structure found and how often, for tuning the rules.
pub fn census(start: &Chess, start_ply: usize, samples: &[Sample]) -> Vec<(String, usize)> {
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for g in samples.iter().filter_map(|s| follow(start, s, AT_PLY.saturating_sub(start_ply))) {
        *count.entry(g.structure).or_default() += 1;
    }
    let mut list: Vec<_> = count.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1));
    list
}

/// `start_ply` is how many half-moves led to `start`. `samples` must hold at least
/// `AT_PLY - start_ply` moves to count.
pub fn group(start: &Chess, start_ply: usize, samples: &[Sample]) -> Structures {
    if start_ply > MAX_START_PLY {
        return Structures::default();
    }
    let games: Vec<Game> = samples.iter().filter_map(|s| follow(start, s, AT_PLY - start_ply)).collect();
    let mut by_name: BTreeMap<&str, Vec<&Game>> = BTreeMap::new();
    for g in &games {
        by_name.entry(&g.structure).or_default().push(g);
    }
    let mut ordered: Vec<(&str, Vec<&Game>)> = by_name.into_iter().filter(|(_, g)| g.len() >= MIN_GROUP).collect();
    ordered.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
    ordered.truncate(SHOWN);
    let listed: usize = ordered.iter().map(|g| g.1.len()).sum();
    let share = |n: usize| (100.0 * n as f64 / games.len().max(1) as f64).round() as u8;
    let groups = ordered
        .into_iter()
        .map(|(name, members)| {
            let points: f64 = members.iter().map(|g| [1.0, 0.5, 0.0][g.result.min(2) as usize]).sum();
            let n = members.len() as f64;
            let mean = points / n;
            let variance = members.iter().map(|g| ([1.0, 0.5, 0.0][g.result.min(2) as usize] - mean).powi(2)).sum::<f64>() / n;
            Group {
                name: name.to_string(),
                games: members.len(),
                pct: share(members.len()),
                white_score: (1000.0 * mean).round() as f32 / 10.0,
                margin: (1960.0 * (variance / n).sqrt()).round() as f32 / 10.0,
                white: routes(&members, 0),
                black: routes(&members, 1),
            }
        })
        .collect();
    Structures { games: games.len(), groups, other_pct: share(games.len() - listed) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explore::play;
    use shakmaty::san::San;

    fn named(moves: &str) -> String {
        let sans: Vec<&str> = moves.split(' ').collect();
        name(play(&sans).unwrap().board())
    }

    #[test]
    fn well_known_structures() {
        assert_eq!(named("e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 a6 Be3 e5"), "Open Sicilian, ...e5");
        assert_eq!(named("d4 Nf6 c4 g6 Nc3 Bg7 e4 d6 Nf3 O-O Be2 e5 d5"), "King's Indian, closed centre");
        assert_eq!(named("d4 d5 c4 e6 Nc3 Nf6 cxd5 exd5 Bg5 c6"), "Carlsbad (Queen's Gambit exchange)");
        assert_eq!(named("e4 e6 d4 d5 e5 c5 c3 Nc6"), "French, advance chain");
    }

    #[test]
    fn groups_games_and_follows_pieces() {
        let start = Chess::default();
        let line = "e4 e5 Nf3 Nc6 Bc4 Bc5 O-O Nf6 d3 d6 c3 O-O Re1 a6 Bb3 Ba7 h3 h6 Nbd2 Re8 Nf1 Be6 Ng3 Qd7";
        let sample = || {
            let mut pos = Chess::default();
            let moves = line
                .split(' ')
                .map(|s| {
                    let m = San::from_ascii(s.as_bytes()).unwrap().to_move(&pos).unwrap();
                    pos.play_unchecked(m);
                    m
                })
                .collect();
            Sample { moves, result: 0 }
        };
        let samples: Vec<Sample> = (0..30).map(|_| sample()).collect();
        let found = group(&start, 0, &samples);
        assert_eq!(found.groups.len(), 1);
        let g = &found.groups[0];
        assert_eq!((g.name.as_str(), g.pct, g.white_score), ("Closed e4 e5 (d3)", 100, 100.0));
        // the knight's tour from b1 to g3 is one route
        assert!(g.white.iter().any(|r| r.text == "Ng3" && r.from == Square::B1 as u8));
    }
}
