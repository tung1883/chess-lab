# Chess lab

Explorer, plans, game review and leak finder over ChessBase databases.

## App
    cd app && npx tauri build             # installer in target/release/bundle/nsis
    cd app && npx tauri dev               # while developing

Five screens, in a light rounded design with its own controls, keyboard use throughout and a sidebar that collapses (`[`):

- **Explorer**: the move record with arrow-key stepping, an engine bar, and next moves, plans, pawn structures and a
  games search for the position. The phase (opening, middlegame, endgame) is detected from the pieces left.
- **My games**: download your games from chess.com or Lichess (all of them), or load a PGN. Statistics, the games list and the
  leak finder.
- **Review**: a game analysed move by move with accuracy, an evaluation graph and move marks.
- **Train**: tactics puzzles mined from the database or your games, solved on the board with mouse or keyboard.
- **Settings**: the database and index, plus board and piece designs from `app/public/chess_theme`.

It reads the index built by `lab index` or by the Settings screen. `tools/drive_app.mjs` runs an end-to-end check of the app
(start it with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`).

## Tools
    lab convert <base.cbh> <out.pgn>      # variations, comments, symbols and arrows
    lab index   <base.cbh> <folder>       # game store and position index
    lab query   <folder> --moves "e4 c5"  # results and next moves
    lab plans   <folder> --moves "e4 c5"  # both sides' plans, as JSON
    lab structures <folder> --moves "d4"  # games grouped by pawn structure

    lab puzzles --index <folder> --count 500 --mode fast   # mine tactics puzzles into puzzles.db

The Train screen's Generate button runs the same miner (about 15 puzzles a second on six cores); it can also
mine the games loaded in My games.

`tools/stability.py` compares structure groups across three disjoint sets of games.
    lab verify  <base.cbh> <export.db>    # decoder vs a cbh2pgn SQLite export

## Status
- Decoder: all 10,546,690 decodable main lines of Mega Database 2024 match the Python reference;
  variations match on a 6,953-game sample (`tools/diff_variations.py`).
- Not decoded: Chess960, "special encoding" and non-encoded records.
- Full index of Mega 2024: 10,546,690 games, 573 million positions, 8.9 GB, built in 90 s.
- Annotations: text, symbols, arrows and coloured squares. The layout was checked against all
  annotated games (`lab check-annotations`); other entry types are skipped. The app does not show
  them yet, only `lab convert` writes them.

Mega Database is a commercial product: do not distribute it or an index built from it.

The CBH layouts and move tables come from cbh2pgn (MIT, see `crates/cbh/NOTICE`).
