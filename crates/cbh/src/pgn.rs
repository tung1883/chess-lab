//! SAN and movetext, in the same token layout python-chess writes (so output can be compared).

use crate::decode::{Promotion, RawMove, Tree};
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, EnPassantMode, FromSetup, Move, Position, PositionError, Role, Square};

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
    write_line(&mut out, tree, 0, start.clone(), variations, true)?;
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

/// Writes the continuation below `node`. Iterative along the main line, recursive for variations.
fn write_line(out: &mut String, tree: &Tree, mut node: u32, mut pos: Chess, variations: bool, mut force: bool) -> Option<()> {
    loop {
        let children = &tree.nodes[node as usize].children;
        let Some(&main) = children.first() else { return Some(()) };
        let before = pos.clone();
        if let Some(n) = number(&pos, force) {
            push(out, &n);
        }
        let san = play(&mut pos, tree.nodes[main as usize].mv)?;
        push(out, &san);
        force = false;
        if variations {
            for &side in &children[1..] {
                push(out, "(");
                let mut side_pos = before.clone();
                if let Some(n) = number(&side_pos, true) {
                    push(out, &n);
                }
                let san = play(&mut side_pos, tree.nodes[side as usize].mv)?;
                push(out, &san);
                write_line(out, tree, side, side_pos, variations, false)?;
                push(out, ")");
                force = true;
            }
        }
        node = main;
    }
}
