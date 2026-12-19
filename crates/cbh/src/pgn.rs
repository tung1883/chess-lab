//! SAN and movetext, in the same token layout python-chess writes (so output can be compared).

use crate::annotations::{Annotation, Note};
use crate::decode::{Promotion, RawMove, Tree};
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, EnPassantMode, FromSetup, Move, Position, PositionError, Role, Square};
use std::collections::HashMap;

/// The legal move matching a decoded one.
pub fn to_move(pos: &Chess, raw: RawMove) -> Option<Move> {
    let RawMove::Normal { from, to, promotion } = raw else { return None };
    UciMove::Normal {
        from: Square::new(from as u32),
        to: Square::new(to as u32),
        promotion: promotion.map(|p| match p {
            Promotion::Queen => Role::Queen,
            Promotion::Rook => Role::Rook,
            Promotion::Bishop => Role::Bishop,
            Promotion::Knight => Role::Knight,
        }),
    }
    .to_move(pos)
    .ok()
}

/// A move as the index stores it. In Chess960 castling is written as the king taking its rook.
pub fn from_move(m: Move, mode: CastlingMode) -> RawMove {
    match m.to_uci(mode) {
        UciMove::Normal { from, to, promotion } => RawMove::Normal {
            from: from as u8,
            to: to as u8,
            promotion: promotion.and_then(|r| match r {
                Role::Queen => Some(Promotion::Queen),
                Role::Rook => Some(Promotion::Rook),
                Role::Bishop => Some(Promotion::Bishop),
                Role::Knight => Some(Promotion::Knight),
                _ => None,
            }),
        },
        _ => RawMove::Null,
    }
}

/// Plays one decoded move, returning its SAN. `None` if it is not legal here.
fn play(pos: &mut Chess, raw: RawMove) -> Option<String> {
    if raw == RawMove::Null {
        *pos = pass(pos)?;
        return Some("--".into());
    }
    let m = to_move(pos, raw)?;
    Some(SanPlus::from_move_and_play_unchecked(pos, m).to_string())
}

/// The position after a null move. Unlike `swap_turn`, the move number advances after Black's,
/// and passing while in check is tolerated (annotators do it).
fn pass(pos: &Chess) -> Option<Chess> {
    let mut setup = pos.to_setup(EnPassantMode::Legal);
    if setup.turn.is_black() {
        setup.fullmoves = setup.fullmoves.saturating_add(1);
    }
    setup.turn = !setup.turn;
    setup.ep_square = None;
    Chess::from_setup(setup, CastlingMode::Standard)
        .or_else(PositionError::ignore_invalid_castling_rights)
        .or_else(PositionError::ignore_impossible_check)
        .ok()
}

fn push(out: &mut String, token: &str) {
    if !out.is_empty() {
        out.push(' ');
    }
    out.push_str(token);
}

/// Movetext of a whole game. With `variations` false only the main line is written.
/// Returns `None` if a move on the written path is illegal (a corrupt game).
pub fn movetext(start: &Chess, tree: &Tree, variations: bool) -> Option<String> {
    let mut out = String::new();
    write_line(&mut out, tree, 0, start.clone(), variations, true, &HashMap::new())?;
    Some(out)
}

/// What annotations add around one move.
#[derive(Default)]
struct Extra {
    before: Vec<String>,
    nags: Vec<String>,
    after: Vec<String>,
}

fn colour(c: u8) -> char {
    match c {
        3 => 'Y',
        4 => 'R',
        _ => 'G',
    }
}

/// Movetext with comments, symbols and drawings.
pub fn annotated_movetext(start: &Chess, tree: &Tree, notes: &[Annotation]) -> Option<String> {
    let mut extras: HashMap<u32, Extra> = HashMap::new();
    let mut game = Vec::new();
    let comment = |t: &str| format!("{{{}}}", t.replace('}', ")").split_whitespace().collect::<Vec<_>>().join(" "));
    let square = |s: u8| Square::new(s as u32).to_string();
    for a in notes {
        // node 0 is the start position, so move n is node n + 1
        let e = a.ply.map(|p| extras.entry(p + 1).or_default());
        match (&a.note, e) {
            (Note::Text { before: true, text, .. }, Some(e)) => e.before.push(comment(text)),
            (Note::Text { text, .. }, Some(e)) => e.after.push(comment(text)),
            (Note::Text { text, .. }, None) => game.push(comment(text)),
            (Note::Symbols(n), Some(e)) => e.nags.extend(n.iter().map(|n| format!("${n}"))),
            (Note::Squares(v), Some(e)) if !v.is_empty() => {
                let list: Vec<String> = v.iter().map(|&(c, s)| format!("{}{}", colour(c), square(s))).collect();
                e.after.push(format!("{{[%csl {}]}}", list.join(",")));
            }
            (Note::Arrows(v), Some(e)) if !v.is_empty() => {
                let list: Vec<String> = v.iter().map(|&(c, a, b)| format!("{}{}{}", colour(c), square(a), square(b))).collect();
                e.after.push(format!("{{[%cal {}]}}", list.join(",")));
            }
            _ => {}
        }
    }
    let mut out = game.join(" ");
    write_line(&mut out, tree, 0, start.clone(), true, true, &extras)?;
    Some(out)
}

fn number(pos: &Chess, force: bool) -> Option<String> {
    let n = pos.fullmoves();
    if pos.turn().is_white() {
        Some(format!("{n}."))
    } else {
        force.then(|| format!("{n}..."))
    }
}

/// One move with its number and annotations.
fn write_move(out: &mut String, pos: &mut Chess, tree: &Tree, node: u32, force: bool, extras: &HashMap<u32, Extra>) -> Option<()> {
    let extra = extras.get(&node);
    for c in extra.iter().flat_map(|e| &e.before) {
        push(out, c);
    }
    if let Some(n) = number(pos, force) {
        push(out, &n);
    }
    let san = play(pos, tree.nodes[node as usize].mv)?;
    push(out, &san);
    for c in extra.iter().flat_map(|e| e.nags.iter().chain(&e.after)) {
        push(out, c);
    }
    Some(())
}

/// Writes the continuation below `node`. Iterative along the main line, recursive for variations.
fn write_line(
    out: &mut String,
    tree: &Tree,
    mut node: u32,
    mut pos: Chess,
    variations: bool,
    mut force: bool,
    extras: &HashMap<u32, Extra>,
) -> Option<()> {
    loop {
        let children = &tree.nodes[node as usize].children;
        let Some(&main) = children.first() else { return Some(()) };
        let before = pos.clone();
        write_move(out, &mut pos, tree, main, force, extras)?;
        // a comment interrupts the flow, so the next move needs its number again
        force = extras.get(&main).is_some_and(|e| !e.after.is_empty());
        if variations {
            for &side in &children[1..] {
                push(out, "(");
                let mut side_pos = before.clone();
                write_move(out, &mut side_pos, tree, side, true, extras)?;
                let again = extras.get(&side).is_some_and(|e| !e.after.is_empty());
                write_line(out, tree, side, side_pos, variations, again, extras)?;
                push(out, ")");
                force = true;
            }
        }
        node = main;
    }
}
