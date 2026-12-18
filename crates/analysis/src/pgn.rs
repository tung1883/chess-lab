//! A small PGN reader: tags and main line. Comments, variations and annotations are skipped.

use shakmaty::fen::Fen;
use shakmaty::san::San;
use shakmaty::{CastlingMode, Chess, Move, Position};
use std::collections::HashMap;

#[derive(Debug)]
pub struct PgnGame {
    pub tags: HashMap<String, String>,
    pub start: Chess,
    pub moves: Vec<Move>,
}

impl PgnGame {
    pub fn tag(&self, key: &str) -> &str { self.tags.get(key).map_or("", String::as_str) }
}

/// Every standard-chess game in `text`. A game is cut at its first unreadable move.
pub fn parse(text: &str) -> Vec<PgnGame> {
    let mut games = Vec::new();
    let mut tags = HashMap::new();
    let mut movetext = String::new();
    for line in text.lines().map(|l| l.trim().trim_start_matches('\u{feff}')) {
        if line.starts_with('[') && line.ends_with("\"]") {
            if !movetext.trim().is_empty() {
                games.extend(game(std::mem::take(&mut tags), &movetext));
                movetext.clear();
            }
            if let Some((key, value)) = line[1..line.len() - 2].split_once(" \"") {
                tags.insert(key.to_string(), value.replace("\\\"", "\"").replace("\\\\", "\\"));
            }
        } else if !line.starts_with('%') {
            movetext.push_str(line.split(';').next().unwrap_or(""));
            movetext.push('\n');
        }
    }
    if !movetext.trim().is_empty() || !tags.is_empty() {
        games.extend(game(tags, &movetext));
    }
    games
}

fn game(tags: HashMap<String, String>, movetext: &str) -> Option<PgnGame> {
    let variant = tags.get("Variant").map(String::as_str).unwrap_or("Standard");
    if !["Standard", "From Position"].contains(&variant) {
        return None;
    }
    let start: Chess = match tags.get("FEN") {
        Some(f) => Fen::from_ascii(f.as_bytes()).ok()?.into_position(CastlingMode::Standard).ok()?,
        None => Chess::default(),
    };
    // drop comments and variations, keeping the main line
    let mut main = String::new();
    let (mut comment, mut depth) = (false, 0u32);
    for c in movetext.chars() {
        match c {
            '{' => comment = true,
            '}' => comment = false,
            _ if comment => {}
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => main.push(c),
            _ => {}
        }
    }
    let mut pos = start.clone();
    let mut moves = Vec::new();
    for token in main.split_whitespace() {
        // "12.e4" and "12...e5" carry their number
        let token = token.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
        let token = token.trim_end_matches(['+', '#', '!', '?']);
        if token.is_empty() || token.starts_with('$') || ["-0", "-1", "1/2-1/2", "/2-1/2", "*"].contains(&token) {
            continue;
        }
        let san = token.replace("0-0-0", "O-O-O").replace("0-0", "O-O");
        let Some(m) = San::from_ascii(san.as_bytes()).ok().and_then(|s| s.to_move(&pos).ok()) else { break };
        pos.play_unchecked(m);
        moves.push(m);
    }
    Some(PgnGame { tags, start, moves })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tags_and_main_line() {
        let text = "[White \"A\"]\n[Result \"1-0\"]\n\n1. e4 {[%clk 0:03:00]} 1... e5 (1... c5 2. Nf3) 2.Nf3! $1 Nc6 3. Bb5 1-0\n\n[White \"B\"]\n\n1. d4 *\n";
        let games = parse(text);
        assert_eq!(games.len(), 2);
        assert_eq!((games[0].tag("White"), games[0].moves.len()), ("A", 5));
        assert_eq!(games[1].moves.len(), 1);
    }
}

#[cfg(test)]
mod speed {
    /// Timing by hand: `PGN=path cargo test --release parse_speed -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn parse_speed() {
        let text = std::fs::read_to_string(std::env::var("PGN").unwrap()).unwrap();
        let t = std::time::Instant::now();
        let games = super::parse(&text);
        let secs = t.elapsed().as_secs_f64();
        let plies: usize = games.iter().map(|g| g.moves.len()).sum();
        println!("{} games, {plies} plies, {:.2}s, {:.0} games/s, {:.1} MB/s", games.len(), secs, games.len() as f64 / secs, text.len() as f64 / 1e6 / secs);
    }
}
