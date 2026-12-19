//! The Database screen: finding games with or without a position, opening one with
//! its annotations, positions similar to one, and the saved studies.

use crate::games::{export, result_text, row, GameRow};
use crate::{reply, walk, AppState, Reply};
use analysis::similar::{self, Similar};
use anyhow::{anyhow, Context, Result};
use cbh::{Database, Note, Tree};
use serde::{Deserialize, Serialize};
use shakmaty::fen::Fen;
use shakmaty::san::{San, SanPlus};
use shakmaty::{Chess, EnPassantMode, Move, Position};
use std::sync::Arc;
use store::{GameFilter, Store};
use tauri::{AppHandle, Emitter, State};

const PAGE: usize = 50;

#[derive(Deserialize)]
pub struct Query {
    player: String,
    event: String,
    eco: String,
    year_from: String,
    year_to: String,
    min_elo: String,
    /// "", "1-0", "1/2-1/2" or "0-1"
    result: String,
    annotated: bool,
    /// Only games reaching the position after these moves, when there are any.
    fen: Option<String>,
    sans: Vec<String>,
}

#[derive(Serialize)]
pub struct Page {
    total: usize,
    rows: Vec<GameRow>,
    /// The index does not yet know which games have notes.
    needs_link: bool,
}

#[tauri::command(async)]
pub fn db_search(state: State<AppState>, query: Query, page: usize) -> Reply<Page> {
    reply((|| {
        let store = state.store()?;
        let number = |s: &str| s.trim().parse::<u16>().unwrap_or(0);
        let (from, to) = (number(&query.year_from), number(&query.year_to));
        let filter = GameFilter {
            player: query.player.trim().to_string(),
            event: query.event.trim().to_string(),
            eco: query.eco.trim().to_string(),
            years: (from > 0 || to > 0).then(|| (from, if to == 0 { u16::MAX } else { to })),
            min_elo: number(&query.min_elo),
            result: ["1-0", "1/2-1/2", "0-1"].iter().position(|r| *r == query.result).map(|i| i as u8),
            annotated: query.annotated,
        };
        let at = if query.fen.is_some() || !query.sans.is_empty() { Some(walk(query.fen.as_deref(), &query.sans)?.0) } else { None };
        let hits = store.search(at.as_ref(), &filter);
        let rows = hits.iter().skip(page * PAGE).take(PAGE).map(|&h| row(&store, h)).collect();
        Ok(Page { total: hits.len(), rows, needs_link: !store.has_links() })
    })())
}

/// Reads the database once more to learn which games have notes.
#[tauri::command(async)]
pub fn link_games(app: AppHandle, state: State<AppState>) -> Reply<()> {
    reply((|| {
        let settings = state.settings.lock().unwrap().clone();
        store::link(settings.database.as_ref(), settings.index.as_ref(), &|stage, done, total| {
            let _ = app.emit("progress", (stage, done, total));
        })?;
        *state.store.lock().unwrap() = None; // reopen with the links
        Ok(())
    })())
}

#[derive(Serialize, Default)]
pub struct MoveView {
    san: String,
    /// The position after the move.
    fen: String,
    from: u8,
    to: u8,
    before: Vec<String>,
    after: Vec<String>,
    nags: Vec<u8>,
    /// (colour, from, to)
    arrows: Vec<(u8, u8, u8)>,
    /// (colour, square)
    squares: Vec<(u8, u8)>,
    /// Other moves tried instead of this one, with their comments.
    variations: Vec<String>,
}

#[derive(Serialize, Default)]
pub struct GameView {
    white: String,
    black: String,
    white_elo: u16,
    black_elo: u16,
    event: String,
    date: String,
    result: String,
    start_fen: String,
    intro: Vec<String>,
    moves: Vec<MoveView>,
    /// For analysing: the text and which game in it.
    pgn: String,
    number: usize,
    annotated: bool,
}

fn fen(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

fn move_view(pos: &mut Chess, m: Move) -> MoveView {
    let (from, to, _) = crate::squares(m);
    let san = SanPlus::from_move_and_play_unchecked(pos, m).to_string();
    MoveView { san, fen: fen(pos), from, to, ..Default::default() }
}

/// The notes of one game, with the languages to show.
struct Notes(Vec<cbh::Annotation>, bool);

impl Notes {
    fn new(list: Vec<cbh::Annotation>) -> Notes {
        // English (or unmarked) text when there is any, otherwise whatever there is
        let english = list.iter().any(|a| matches!(&a.note, Note::Text { language: 0 | 42, .. }));
        Notes(list, english)
    }
    fn shown(&self, note: &Note) -> bool {
        !self.1 || !matches!(note, Note::Text { language, .. } if *language != 0 && *language != 42)
    }
    fn of(&self, ply: Option<u32>) -> impl Iterator<Item = &Note> {
        self.0.iter().filter(move |a| a.ply == ply && self.shown(&a.note)).map(|a| &a.note)
    }
    /// Comments before or after the move at `node` of the tree.
    fn texts(&self, node: usize, before: bool) -> Vec<String> {
        self.of(Some(node as u32 - 1))
            .filter_map(|n| match n {
                Note::Text { before: b, text, .. } if *b == before && !text.trim().is_empty() => Some(text.trim().to_string()),
                _ => None,
            })
            .collect()
    }
}

/// One side line as text: its moves, comments and further branches.
fn variation(tree: &Tree, notes: &Notes, mut pos: Chess, mut node: usize, depth: u8) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut first = true;
    while let Some(m) = cbh::to_move(&pos, tree.nodes[node].mv) {
        out.extend(notes.texts(node, true));
        let number = if pos.turn().is_white() { format!("{}.", pos.fullmoves()) } else if first { format!("{}...", pos.fullmoves()) } else { String::new() };
        out.push(format!("{number}{}", SanPlus::from_move_and_play_unchecked(&mut pos, m)));
        out.extend(notes.texts(node, false));
        first = false;
        let Some((&main, others)) = tree.nodes[node].children.split_first() else { break };
        if depth < 3 {
            for &alt in others {
                out.push(format!("({})", variation(tree, notes, pos.clone(), alt as usize, depth + 1)));
            }
        }
        node = main as usize;
    }
    out.join(" ")
}

fn annotated(db: &Database, record: usize, view: &mut GameView) -> Option<()> {
    let game = db.game(db.header(record)).ok()?;
    let notes = Notes::new(db.annotations(record).unwrap_or_default());
    let mut pos = game.start.clone();
    let mut node = 0;
    view.intro = notes.of(None).filter_map(|n| match n { Note::Text { text, .. } => Some(text.clone()), _ => None }).collect();
    while let Some(&next) = game.tree.nodes[node].children.first() {
        let variations = game.tree.nodes[node].children[1..].iter().map(|&alt| variation(&game.tree, &notes, pos.clone(), alt as usize, 0)).collect();
        node = next as usize;
        let Some(m) = cbh::to_move(&pos, game.tree.nodes[node].mv) else { break };
        let mut v = move_view(&mut pos, m);
        v.variations = variations;
        v.before = notes.texts(node, true);
        v.after = notes.texts(node, false);
        for n in notes.of(Some(node as u32 - 1)) {
            match n {
                Note::Symbols(s) => v.nags.extend(s),
                Note::Arrows(a) => v.arrows.extend(a),
                Note::Squares(s) => v.squares.extend(s),
                _ => {}
            }
        }
        view.moves.push(v);
    }
    Some(())
}

fn database(state: &AppState) -> Result<Arc<Database>> {
    let mut slot = state.database.lock().unwrap();
    if slot.is_none() {
        let path = state.settings.lock().unwrap().database.clone();
        *slot = Some(Arc::new(Database::open(path.as_ref())?));
    }
    slot.clone().context("no database")
}

fn main_line(view: &mut GameView, start: &Chess, moves: impl IntoIterator<Item = Move>) {
    let mut pos = start.clone();
    view.moves = moves.into_iter().map(|m| move_view(&mut pos, m)).collect();
}

fn from_index(state: &AppState, store: &Store, id: u32) -> Result<GameView> {
    if id as usize >= store.len() {
        return Err(anyhow!("no such game"));
    }
    let r = store.record(id);
    let start = store.start(id);
    let mut view = GameView {
        white: store.player(r.white),
        black: store.player(r.black),
        white_elo: r.white_elo,
        black_elo: r.black_elo,
        event: store.event(r.event).0,
        date: if r.year == 0 { String::new() } else { r.year.to_string() },
        result: result_text(r.result).into(),
        start_fen: fen(&start),
        pgn: export(store, id)?,
        ..Default::default()
    };
    // without the database the moves still show, just not the notes
    if let (Some((record, notes)), Ok(db)) = (store.link_of(id), database(state)) {
        if record > 0 && record < db.len() && db.header(record).white_id() == r.white && annotated(&db, record, &mut view).is_some() {
            view.annotated = notes;
            return Ok(view);
        }
    }
    let mut pos = start.clone();
    let mut moves = Vec::new();
    for raw in store.moves(id) {
        let Some(m) = cbh::to_move(&pos, raw) else { break };
        pos.play_unchecked(m);
        moves.push(m);
    }
    main_line(&mut view, &start, moves);
    Ok(view)
}

#[tauri::command(async)]
pub fn game_view(state: State<AppState>, id: u32) -> Reply<GameView> {
    reply(state.store().and_then(|s| from_index(&state, &s, id)))
}

#[tauri::command(async)]
pub fn pgn_view(text: String, number: usize) -> Reply<GameView> {
    reply((|| {
        let games = analysis::pgn::parse(&text);
        let g = games.get(number).ok_or_else(|| anyhow!("no readable game in that text"))?;
        let mut view = GameView {
            white: g.tag("White").into(),
            black: g.tag("Black").into(),
            white_elo: g.tag("WhiteElo").parse().unwrap_or(0),
            black_elo: g.tag("BlackElo").parse().unwrap_or(0),
            event: g.tag("Event").into(),
            date: g.tag("Date").into(),
            result: g.tag("Result").into(),
            start_fen: fen(&g.start),
            number,
            ..Default::default()
        };
        main_line(&mut view, &g.start, g.moves.clone());
        view.pgn = text;
        Ok(view)
    })())
}

/// Positions sharing the idea of this one. `plan` is what should happen next, in SAN.
#[tauri::command(async)]
pub fn similar_positions(state: State<AppState>, fen: Option<String>, sans: Vec<String>, plan: Vec<String>) -> Reply<Similar> {
    reply((|| {
        let (pos, _) = walk(fen.as_deref(), &sans)?;
        let mut next = pos.clone();
        let mut moves = Vec::new();
        for san in &plan {
            let m = San::from_ascii(san.trim_end_matches(['+', '#']).as_bytes())?.to_move(&next).map_err(|_| anyhow!("{san} is not legal there"))?;
            next.play_unchecked(m);
            moves.push(m);
        }
        Ok(similar::find(&*state.store()?, &pos, &moves))
    })())
}

