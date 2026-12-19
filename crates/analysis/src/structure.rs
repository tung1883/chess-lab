//! Structure-first plans: classify each game by its pawn structure at move 12, then report
//! where the pieces usually went, from the position being looked at.

use crate::plans::Sample;
use serde::Serialize;
use shakmaty::{Board, Chess, Color, File, Move, Position, Role, Square};
use std::collections::{BTreeMap, HashMap};

/// Half-moves from the start of the game at which the structure is read (move 12).
pub const AT_PLY: usize = 24;
/// Deeper than this there is too little left to group.
pub const MAX_START_PLY: usize = 19;
const SHOWN: usize = 8;
/// A piece or pawn route is listed when this share of the group plays it.
const TYPICAL: f64 = 0.40;
const ROUTES: usize = 8;
/// Smaller groups are too noisy to describe.
const MIN_GROUP: usize = 25;

#[derive(Clone, Debug, Serialize)]
pub struct Route {
    pub from: u8,
    pub to: u8,
    /// Squares passed through, `from` and `to` included, the way most games went.
    pub path: Vec<u8>,
    pub text: String,
    pub pct: u8,
    /// Typical (median) move number at which the piece arrives. Routes are listed in this order.
    pub by: u32,
    /// Of the games playing both this route and the next one listed, the share that finish this
    /// one first. `None` for the last.
    pub before_next: Option<u8>,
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

/// One piece's way across the board, or one entry of a pawn's: an advance or a capture. A step to
/// the third rank is preparation, so it merges into the advance after it (h3-h4 counts as h4).
#[derive(Clone)]
struct Trail {
    color: Color,
    role: Role,
    /// Squares passed through, the first being where it set out from.
    path: Vec<u8>,
    /// Move number of the last step, and whether that step took something.
    number: u32,
    captured: bool,
    /// A rook that has only moved as part of castling, which `O-O` already says.
    castled_only: bool,
}

impl Trail {
    fn new(color: Color, role: Role, square: Square) -> Trail {
        Trail { color, role, path: vec![square as u8], number: 0, captured: false, castled_only: false }
    }
    fn step(&mut self, to: Square, number: u32, captured: bool) {
        self.path.push(to as u8);
        (self.number, self.captured, self.castled_only) = (number, captured, false);
    }
    /// It went somewhere, and not just back to where it started.
    fn counts(&self) -> bool {
        !self.castled_only && self.path.first() != self.path.last()
    }
}

/// The trails of the pieces on the board, and the finished ones: a move still counts after its
/// piece is traded.
struct Trails {
    live: HashMap<Square, Trail>,
    done: Vec<Trail>,
}

impl Trails {
    fn new(board: &Board) -> Trails {
        let live = board.occupied().into_iter().filter_map(|s| board.piece_at(s).map(|p| (s, Trail::new(p.color, p.role, s)))).collect();
        Trails { live, done: Vec::new() }
    }
    fn finish(&mut self, trail: Trail) {
        if trail.counts() {
            self.done.push(trail);
        }
    }
    fn take(&mut self, square: Square) {
        if let Some(t) = self.live.remove(&square) {
            self.finish(t);
        }
    }
    fn walk(&mut self, from: Square, to: Square, number: u32, captured: bool, promotion: Option<Role>) {
        let Some(mut t) = self.live.remove(&from) else { return };
        let color = t.color;
        if t.role != Role::Pawn {
            t.step(to, number, captured);
            self.live.insert(to, t);
            return;
        }
        if captured {
            // the advances so far are one entry, the capture another
            self.finish(t);
            let mut capture = Trail::new(color, Role::Pawn, from);
            capture.step(to, number, true);
            self.finish(capture);
            t = Trail::new(color, Role::Pawn, to);
        } else {
            // an advance past the third rank is a move of its own: ...c5 stays listed after ...c4
            let last = t.path[t.path.len() - 1] / 8;
            let rank = if color == Color::White { last } else { 7 - last };
            if t.path.len() > 1 && rank > 2 {
                self.finish(t);
                t = Trail::new(color, Role::Pawn, from);
            }
            t.step(to, number, false);
        }
        if let Some(role) = promotion {
            self.finish(t);
            t = Trail::new(color, role, to);
        }
        self.live.insert(to, t);
    }
    fn castle(&mut self, king: Square, rook: Square, number: u32) {
        let rank = king.rank();
        let short = rook.file() > king.file();
        let (kf, rf) = if short { (File::G, File::F) } else { (File::C, File::D) };
        let (k, r) = (self.live.remove(&king), self.live.remove(&rook));
        if let Some(mut k) = k {
            let to = Square::from_coords(kf, rank);
            k.step(to, number, false);
            self.live.insert(to, k);
        }
        if let Some(mut r) = r {
            let to = Square::from_coords(rf, rank);
            let unmoved = r.path.len() == 1;
            r.step(to, number, false);
            r.castled_only = unmoved;
            self.live.insert(to, r);
        }
    }
    fn finished(mut self) -> Vec<Trail> {
        self.done.extend(self.live.into_values().filter(Trail::counts));
        self.done
    }
}

struct Game {
    structure: String,
    result: u8,
    routes: Vec<Trail>,
}

fn follow(start: &Chess, sample: &Sample, plies: usize) -> Option<Game> {
    if sample.moves.len() < plies {
        return None;
    }
    let mut pos = start.clone();
    let mut trails = Trails::new(start.board());
    for &m in sample.moves.iter().take(plies) {
        if !pos.is_legal(m) {
            return None;
        }
        let number = pos.fullmoves().get();
        match m {
            Move::Normal { from, to, capture, promotion, .. } => {
                if capture.is_some() {
                    trails.take(to);
                }
                trails.walk(from, to, number, capture.is_some(), promotion);
            }
            Move::EnPassant { from, to } => {
                trails.take(Square::from_coords(to.file(), from.rank()));
                trails.walk(from, to, number, true, None);
            }
            Move::Castle { king, rook } => trails.castle(king, rook, number),
            Move::Put { .. } => {}
        }
        pos.play_unchecked(m);
    }
    Some(Game { structure: name(pos.board()), result: sample.result, routes: trails.finished() })
}

fn routes(games: &[&Game], side: usize) -> Vec<Route> {
    let color = if side == 0 { Color::White } else { Color::Black };
    // each game's entries by where they start and end, once each, the earliest
    let per_game: Vec<BTreeMap<(u8, u8), &Trail>> = games
        .iter()
        .map(|g| {
            let mut own: BTreeMap<(u8, u8), &Trail> = BTreeMap::new();
            for t in g.routes.iter().filter(|t| t.color == color) {
                let kept = own.entry((t.path[0], t.path[t.path.len() - 1])).or_insert(t);
                if t.number < kept.number {
                    *kept = t;
                }
            }
            own
        })
        .collect();
    #[derive(Default)]
    struct Count<'a> {
        games: usize,
        captures: usize,
        role: Option<Role>,
        ways: BTreeMap<&'a [u8], usize>,
        numbers: Vec<u32>,
    }
    let mut count: BTreeMap<(u8, u8), Count> = BTreeMap::new();
    for (&key, t) in per_game.iter().flatten() {
        let c = count.entry(key).or_default();
        c.games += 1;
        c.captures += usize::from(t.captured);
        c.role = Some(t.role);
        *c.ways.entry(&t.path).or_default() += 1;
        c.numbers.push(t.number);
    }
    let mut common: Vec<_> = count.into_iter().filter(|(_, c)| c.games as f64 >= TYPICAL * games.len() as f64).collect();
    common.sort_by(|a, b| b.1.games.cmp(&a.1.games).then(a.0.cmp(&b.0)));
    let mut list: Vec<Route> = common
        .into_iter()
        .take(ROUTES)
        .filter_map(|((from, to), Count { games: n, captures, role, ways, mut numbers })| {
            let role = role?;
            numbers.sort_unstable();
            let by = numbers[(numbers.len() - 1) / 2];
            // most played, the shorter one on a tie
            let path = ways.into_iter().max_by_key(|&(p, k)| (k, std::cmp::Reverse(p.len()))).map_or_else(|| vec![from, to], |(p, _)| p.to_vec());
            let target = Square::new(to as u32);
            let castled = role == Role::King && (from as i32 - to as i32).abs() == 2;
            let text = match role {
                Role::Pawn if Square::new(from as u32).file() != target.file() => format!("{}x{target}", Square::new(from as u32).file().char()),
                Role::Pawn => target.to_string(),
                _ if castled => if to > from { "O-O".into() } else { "O-O-O".into() },
                r => {
                    let squares: Vec<String> = path[1..].iter().map(|&s| Square::new(s as u32).to_string()).collect();
                    let mut way = squares.join("-");
                    // most games got to the last square by taking something there
                    if 2 * captures > n {
                        match way.rfind('-') {
                            Some(i) => way.replace_range(i..=i, "x"),
                            None => way.insert(0, 'x'),
                        }
                    }
                    format!("{}{way}", r.upper_char())
                }
            };
            let pct = (100.0 * n as f64 / games.len() as f64).round() as u8;
            Some(Route { from, to, path, text, pct, by, before_next: None })
        })
        .collect();
    list.sort_by(|a, b| a.by.cmp(&b.by).then(b.pct.cmp(&a.pct)));
    for i in 1..list.len() {
        let (a, b) = ((list[i - 1].from, list[i - 1].to), (list[i].from, list[i].to));
        let (mut both, mut first) = (0usize, 0.0);
        for own in &per_game {
            if let (Some(x), Some(y)) = (own.get(&a), own.get(&b)) {
                both += 1;
                // the same move (castling) counts half
                first += if x.number < y.number { 1.0 } else if x.number == y.number { 0.5 } else { 0.0 };
            }
        }
        list[i - 1].before_next = (both > 0).then(|| (100.0 * first / both as f64).round() as u8);
    }
    list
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

    /// The one group formed by thirty copies of a game.
    fn grouped(line: &str) -> Structures {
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
        group(&Chess::default(), 0, &samples)
    }

    fn texts(routes: &[Route]) -> Vec<&str> {
        routes.iter().map(|r| r.text.as_str()).collect()
    }

    #[test]
    fn groups_games_and_follows_pieces() {
        let found = grouped("e4 e5 Nf3 Nc6 Bc4 Bc5 O-O Nf6 d3 d6 c3 O-O Re1 a6 Bb3 Ba7 h3 h6 Nbd2 Re8 Nf1 Be6 Ng3 Qd7");
        assert_eq!(found.groups.len(), 1);
        let g = &found.groups[0];
        assert_eq!((g.name.as_str(), g.pct, g.white_score), ("Closed e4 e5 (d3)", 100, 100.0));
        // the knight's tour from b1 to g3 is one route
        let tour = [Square::B1, Square::D2, Square::F1, Square::G3].map(|s| s as u8);
        assert!(g.white.iter().any(|r| r.text == "Nd2-f1-g3" && r.path == tour));
        assert!(g.white.windows(2).all(|w| w[0].by <= w[1].by && w[0].before_next >= Some(50)), "{:?}", g.white);
    }

    #[test]
    fn a_traded_pawn_keeps_its_moves() {
        let found = grouped("e4 e6 d4 d5 e5 c5 c3 Nc6 Nf3 Qb6 a3 cxd4 cxd4 Nh6 b4 Nf5 Bb2 Be7 g4 Nh4 Nxh4 Bxh4 Nc3 Bd7");
        let g = &found.groups[0];
        let black = texts(&g.black);
        assert!(black.contains(&"c5") && black.contains(&"cxd4"), "{black:?}");
    }

    #[test]
    fn a_later_advance_does_not_hide_the_break() {
        let found = grouped("e4 e6 d4 d5 e5 c5 c3 Nc6 Nf3 Qb6 a3 c4 Nbd2 Na5 Rb1 Bd7 h4 Ne7 h5 h6 g3 O-O-O Bh3 Kb8");
        let black = texts(&found.groups[0].black);
        assert!(black.contains(&"c5") && black.contains(&"c4"), "{black:?}");
    }

    #[test]
    fn a_traded_piece_keeps_its_route() {
        let found = grouped("e4 e5 Nf3 Nc6 Bb5 a6 Bxc6 dxc6 O-O f6 d4 exd4 Nxd4 c5 Nb3 Qxd1 Rxd1 Bg4 f3 Bd7 Nc3 O-O-O Be3 b6");
        let white = &found.groups[0].white;
        let way = [Square::F1, Square::B5, Square::C6].map(|s| s as u8);
        assert!(white.iter().any(|r| r.text == "Bb5xc6" && r.path == way), "{:?}", texts(white));
    }

    #[test]
    fn castling_and_double_advances_are_listed_once() {
        // the last twelve half-moves go back and forth, so they add nothing
        let found = grouped("e4 e5 Nf3 Nc6 Bc4 Bc5 O-O Nf6 h3 a6 h4 a5 Nc3 Rb8 Nb1 Ra8 Nc3 Rb8 Nb1 Ra8 Nc3 Rb8 Nb1 Ra8");
        let white = texts(&found.groups[0].white);
        assert_eq!(white, ["e4", "Nf3", "Bc4", "O-O", "h4"]);
        assert_eq!(texts(&found.groups[0].black), ["e5", "Nc6", "Bc5", "Nf6", "a5"]);
    }
}
