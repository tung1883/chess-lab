//! Evidence for the two things the file structure cannot show by itself: which move an entry
//! belongs to, and how squares are numbered.

use anyhow::Result;
use cbh::{Database, Note, RawMove};
use rayon::prelude::*;
use shakmaty::{Chess, Position, Square};
use std::path::Path;

#[derive(Default, Clone, Copy)]
struct Tally {
    games: u64,
    damaged: u64,
    entries: u64,
    out_of_range: u64,
    arrows: u64,
    /// arrows starting on a piece: squares read file by file / rank by rank
    on_piece: u64,
    on_piece_other: u64,
    /// "resigns" comments in games with variations: on the last main-line move, by the two orders
    resigns: u64,
    at_end_storage_order: u64,
    at_end_mainline_count: u64,
    /// arrows after the first branch point: on a piece by storage order / by PGN reading order
    branch_arrows: u64,
    branch_storage: u64,
    branch_pgn: u64,
}

fn add(mut a: Tally, b: Tally) -> Tally {
    a.games += b.games;
    a.damaged += b.damaged;
    a.entries += b.entries;
    a.out_of_range += b.out_of_range;
    a.arrows += b.arrows;
    a.on_piece += b.on_piece;
    a.on_piece_other += b.on_piece_other;
    a.resigns += b.resigns;
    a.at_end_storage_order += b.at_end_storage_order;
    a.at_end_mainline_count += b.at_end_mainline_count;
    a.branch_arrows += b.branch_arrows;
    a.branch_storage += b.branch_storage;
    a.branch_pgn += b.branch_pgn;
    a
}

fn one(db: &Database, i: usize) -> Tally {
    let mut t = Tally::default();
    let header = db.header(i);
    if header.annotation_offset() == 0 {
        return t;
    }
    let Ok(game) = db.game(header) else { return t };
    let Some(notes) = db.annotations(i) else {
        t.damaged = 1;
        return t;
    };
    t.games = 1;
    // the position after each node
    let mut positions: Vec<Option<Chess>> = vec![None; game.tree.nodes.len()];
    positions[0] = Some(game.start.clone());
    for (n, node) in game.tree.nodes.iter().enumerate() {
        for &child in &node.children {
            positions[child as usize] = positions[n].clone().and_then(|mut p| {
                let raw = game.tree.nodes[child as usize].mv;
                if raw == RawMove::Null {
                    return p.swap_turn().ok();
                }
                let m = cbh::to_move(&p, raw)?;
                p.play_unchecked(m);
                Some(p)
            });
        }
    }
    let branched = game.tree.nodes.iter().any(|n| n.children.len() > 1);
    let mut last = 0usize;
    let mut length = 0u32;
    while let Some(&next) = game.tree.nodes[last].children.first() {
        last = next as usize;
        length += 1;
    }
    // PGN reading order: a move, then the alternatives to it, then what follows
    fn pgn_order(tree: &cbh::Tree, node: usize, out: &mut Vec<usize>) {
        let mut node = node;
        while let Some(&main) = tree.nodes[node].children.first() {
            out.push(main as usize);
            for &side in &tree.nodes[node].children[1..] {
                out.push(side as usize);
                pgn_order(tree, side as usize, out);
            }
            node = main as usize;
        }
    }
    let mut reading = Vec::new();
    if branched && notes.iter().any(|a| matches!(a.note, Note::Arrows(_))) {
        pgn_order(&game.tree, 0, &mut reading);
    }
    // the first node where the two orders disagree
    let first_difference = reading.iter().enumerate().find(|&(i, &n)| n != i + 1).map(|(i, _)| i);
    for a in &notes {
        t.entries += 1;
        let Some(ply) = a.ply else { continue };
        let node = ply as usize + 1;
        if node >= game.tree.nodes.len() {
            t.out_of_range += 1;
            continue;
        }
        match &a.note {
            Note::Arrows(list) => {
                if first_difference.is_some_and(|d| ply as usize >= d) {
                    let on = |n: usize, from: u8| positions[n].as_ref().is_some_and(|p| p.board().occupied().contains(Square::new(from as u32)));
                    for &(_, from, _) in list {
                        t.branch_arrows += 1;
                        t.branch_storage += on(node, from) as u64;
                        t.branch_pgn += reading.get(ply as usize).is_some_and(|&n| on(n, from)) as u64;
                    }
                }
                if let Some(pos) = &positions[node] {
                    for &(_, from, _) in list {
                        t.arrows += 1;
                        let at = |s: u8| pos.board().occupied().contains(Square::new(s as u32));
                        t.on_piece += at(from) as u64;
                        t.on_piece_other += at(from / 8 + from % 8 * 8) as u64;
                    }
                }
            }
            Note::Text { text, .. } if branched && text.to_lowercase().contains("resigns") => {
                t.resigns += 1;
                t.at_end_storage_order += (node == last) as u64;
                t.at_end_mainline_count += (ply + 1 == length) as u64;
            }
            _ => {}
        }
    }
    t
}

pub fn check(path: &Path) -> Result<()> {
    let db = Database::open(path)?;
    let t = (1..db.len()).into_par_iter().map(|i| one(&db, i)).reduce(Tally::default, add);
    println!("{} annotated games, {} damaged blocks, {} entries, {} past the last move", t.games, t.damaged, t.entries, t.out_of_range);
    println!(
        "arrows starting on a piece: {:.1}% (file by file) vs {:.1}% (rank by rank), of {}",
        100.0 * t.on_piece as f64 / t.arrows as f64,
        100.0 * t.on_piece_other as f64 / t.arrows as f64,
        t.arrows
    );
    println!(
        "\"resigns\" in games with variations, on the last main-line move: {} by storage order, {} counting main-line moves, of {}",
        t.at_end_storage_order, t.at_end_mainline_count, t.resigns
    );
    println!(
        "arrows where the two orders differ: {:.1}% start on a piece by storage order, {:.1}% by PGN order, of {}",
        100.0 * t.branch_storage as f64 / t.branch_arrows as f64,
        100.0 * t.branch_pgn as f64 / t.branch_arrows as f64,
        t.branch_arrows
    );
    Ok(())
}
