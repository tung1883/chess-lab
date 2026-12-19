# Using Chess Lab

## First run

1. Open **Settings** and give the path of your ChessBase database (`.cbh`) and a
   folder for the index.
2. Press **Build index**. Mega Database 2024 (10.5 million games) makes an index
   of about 9 GB. An interrupted build continues where it stopped.
3. If Stockfish is not found, press **Download Stockfish**.

The database is only read. An index built from a commercial database is for your
own use: do not pass it on.

## Explorer

Play moves on the board or pick them from the list. The tabs show:

- **Next moves**: how often each was played and how it scored.
- **Plans**: what each side goes on to do, and by which move.
- **Structures**: the pawn structures the games reach, with their plans.
- **Games**: the games that reached this position.
- **Similar**: other positions with similar ideas.

The phase (opening, middlegame, endgame) is detected from the pieces left. With
seven pieces or fewer, **Endgame answer** asks the Lichess tablebase.

## Database

Search by player, event, opening code, year, rating or result. An opened game
shows its annotations. **Analyse** adds accuracy, an evaluation graph and move
marks.

An index built before annotations were supported needs linking once, with the
button on this screen.

## My games

Download your games from chess.com or Lichess, or load a PGN. **Find my leaks**
checks the opening moves you have played repeatedly with the engine, and shows a
better one.

## Train

Puzzles come from your own mining or from the Lichess puzzle database, which is
downloaded once. **Generate puzzles** mines the database or your games.

## Board and keys

- Drag with the right button to draw arrows.
- `[` collapses the sidebar.
- Extra board and piece images go in `app/public/chess_theme`, named as in
  `app/src/themes.js`. None are included.
