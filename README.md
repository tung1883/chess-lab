# Chess lab

Explorer, plans, game review and leak finder over ChessBase databases. Free and open source.

Windows. You need [Rust](https://rustup.rs), [Node](https://nodejs.org) and your own ChessBase database (`.cbh`); none
is included. Stockfish can be downloaded from the Settings screen.

Chess lab is an independent project, not affiliated with or endorsed by ChessBase, Lichess or chess.com.

## App
    cd app && npm install
    cd app && npx tauri build             # installer in target/release/bundle/nsis
    cd app && npx tauri dev               # while developing

Five screens, in a light rounded design with its own controls, keyboard use throughout and a sidebar that collapses (`[`):

- **Explorer**: the move record with arrow-key stepping, an engine bar, and next moves, plans, pawn structures, a games
  search and similar positions. The phase (opening, middlegame, endgame) is detected from the pieces left.
- **Database**: search games by player, event, opening code, year, rating or result. An opened game shows its
  annotations; **Analyse** adds accuracy, an evaluation graph and move marks.
- **My games**: download your games from chess.com or Lichess (all of them), or load a PGN. Statistics, the games list and the
  leak finder.
- **Train**: tactics puzzles mined from the database or your games, two or more moves each, after the opponent's last move.
- **Settings**: the database and index, plus board and piece designs (your own images in `app/public/chess_theme`, see
  `app/src/themes.js`).

Drag with the right button to draw arrows on a board.

It reads the index built by `lab index` or by the Settings screen. `tools/drive_app.mjs` runs an end-to-end check of the app
(start it with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`).

## Tools
    lab convert <base.cbh> <out.pgn>      # variations, comments, symbols and arrows
    lab index   <base.cbh> <folder>       # game store and position index
    lab query   <folder> --moves "e4 c5"  # results and next moves
    lab plans   <folder> --moves "e4 c5"  # both sides' plans, as JSON
    lab structures <folder> --moves "d4"  # games grouped by pawn structure

    lab puzzles --index <folder> --count 500 --mode fast   # mine tactics puzzles into puzzles.db

The Train screen's Generate button runs the same miner (1 or 2 puzzles a second on six cores); it can also
mine the games loaded in My games.

`tools/stability.py` compares structure groups across three disjoint sets of games.
    lab verify  <base.cbh> <export.db>    # decoder vs a cbh2pgn SQLite export

## Status
- Decoder: all 10,546,690 decodable main lines of Mega Database 2024 match the Python reference;
  variations match on a 6,953-game sample (`tools/diff_variations.py`).
- Not decoded: Chess960, "special encoding" and non-encoded records.
- Full index of Mega 2024: 10,546,690 games, 573 million positions, 8.9 GB, built in 90 s.
- Annotations: text, symbols, arrows and coloured squares. The layout was checked against all
  annotated games (`lab check-annotations`); other entry types are skipped. The app reads them from the
  database itself; an index built before this needs `lab link <base.cbh> <folder>` (or the button on the
  Database screen) once.

Mega Database is a commercial product: do not distribute it or an index built from it.

The CBH layouts and move tables come from cbh2pgn (MIT, see `crates/cbh/NOTICE`).

## Licence and credits
MIT, see `LICENSE`.

- CBH record layouts and move tables: [cbh2pgn](https://github.com/asdfjkl/cbh2pgn), MIT (`crates/cbh/NOTICE`).
- Piece drawings: Colin M.L. Burnett, CC BY-SA 3.0, as bundled with python-chess (`app/src/pieces.js`).
- Puzzles: the [Lichess puzzle database](https://database.lichess.org), CC0, downloaded on request.
- Engine: [Stockfish](https://stockfishchess.org), GPLv3, downloaded on request and run as a separate program.
