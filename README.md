<h1>
<p align="center">
  <img src="docs/images/logo.png" alt="Chess Lab logo" width="128">
  <br>Chess Lab
</h1>
  <p align="center">
    Learn the plan, not just the move.
    <br />
    Train your plans, pawn structures and openings on real games.
    <br />
    <a href="#about">About</a>
    ·
    <a href="#download">Download</a>
    ·
    <a href="#documentation">Documentation</a>
    ·
    <a href="CONTRIBUTING.md">Contributing</a>
    ·
    <a href="HACKING.md">Developing</a>
  </p>
</p>

![Demo: the plans of both sides, the pawn structure, the replies to an opening move, and the game database](docs/images/demo.webp)

<p align="center"><a href="docs/images/demo.mp4">Watch it with sound</a> (18 seconds)</p>

## About

Knowing the next move only gets you so far. Once your opponent leaves the line
you remember, what helps is knowing what you are trying to do. Chess Lab learns
that from a database of games and helps you train it:

1. **Plans.** See what strong players went on to do from your position, for both
   sides: how often, by which move, and how it scored.
2. **Pawn structures.** See which structures your opening leads to, and how each
   side plays them, so you are ready when the theory ends.
3. **Opening explorer.** Try moves, compare how they score, and find the ones in
   your own games that keep costing you.
4. **Your database.** Search millions of games, read the annotations, analyse,
   and turn games into puzzles to solve.

Everything runs on your computer. Chess Lab goes online only when you ask it to:
to download your games, the free game set or the Lichess puzzles, to fetch Stockfish, to look up an
endgame, or to open a position on Lichess.

Chess Lab is an independent project, not affiliated with or endorsed by
ChessBase, Lichess or chess.com.

## How it helps you train

| To get better at | Use |
| --- | --- |
| **Knowing what to do next** | Explorer > **Plans**: play through your position and compare your idea with the usual ones |
| **Playing your structures** | Explorer > **Structures**: study the plans of each structure your opening reaches |
| **Your openings** | Explorer > **Next moves**, and **My games** to find the moves you keep getting wrong |
| **Understanding strong play** | **Database**: search, read annotated games, analyse them |
| **Tactics** | **Train**: puzzles from the database, from your own games, or from Lichess |

The interface is in English and Vietnamese.

![The usual plans of both sides in the Queen's Gambit exchange](docs/images/plans.png)

![The pawn structures that position leads to](docs/images/structures.png)

![A tactics puzzle](docs/images/train.png)

## Download

Get the file for your system from the
[latest release](https://github.com/tung1883/chess-lab/releases/latest). It is
an early version and none of the installers are signed.

| System | File | First run |
| --- | --- | --- |
| Windows | `-setup.exe` | SmartScreen can warn you: **More info**, then **Run anyway** |
| macOS | `_aarch64.dmg` for Apple Silicon (M1 and later), `_x64.dmg` for Intel | If macOS blocks it, allow it in **System Settings > Privacy & Security** |
| Linux | `.AppImage` or `.deb` | Make the AppImage executable, then run it |

The macOS builds start and index the free games on GitHub's test machines, but
neither they nor the Linux builds have been tried by a person yet. To build it yourself instead, see [Developing Chess Lab](HACKING.md).

Then give it games, on the Settings screen:

- **No database?** Press **Download games**: over-the-board tournaments broadcast
  on Lichess, both players 2200 or more: about 275,000 games, ready in ten
  minutes or so on a fast connection (800 MB to download).
- **Your own games:** point it at a ChessBase database (`.cbh`) or a PGN file
  (`.pgn`, `.pgn.zst`) and press **Build index**.

## Documentation

- [Using Chess Lab](docs/usage.md): the index, the screens and the keys.
- [Developing Chess Lab](HACKING.md): build, tests, layout and the command line tool.

## Contributing and Developing

Reports of databases that Chess Lab cannot read, or reads wrongly, are the most
useful thing you can send. Read [Contributing to Chess Lab](CONTRIBUTING.md)
first, and [Developing Chess Lab](HACKING.md) to build it.

## Roadmap and Status

Chess Lab is new. It is used by its author, with one large database,
and has not yet been used widely.

|  #  | Step | Status |
| :-: | --- | :----: |
| 1 | Plans for both sides from any position | ✅ |
| 2 | Pawn structures and their plans | ✅ |
| 3 | Opening explorer and your recurring mistakes | ✅ |
| 4 | Reading `.cbh` databases: search, annotations, analysis | ✅ |
| 5 | Tactics puzzles | ✅ |
| 6 | A signed installer | ❌ |
| 7 | Building from PGN, and a free game set without ChessBase | ✅ |
| 8 | Chess960 games from PGN (not yet from ChessBase files) | ⚠️ |
| 9 | macOS and Linux (builds, not yet tried on a real machine) | ⚠️ |

## Related projects

Other projects by the same author:

- [Umbr](https://github.com/tung1883/umbr): Run several AI coding agents, each on its own account.
- [Totality](https://github.com/tung1883/totality): A fast file manager for Windows that reads and writes Mac disks.
- [cbh2pgn](https://github.com/tung1883/cbh2pgn): Convert chess databases from `.cbh` to `.pgn`.

## License

[MIT](LICENSE)

- CBH record layouts and move tables: [cbh2pgn](https://github.com/asdfjkl/cbh2pgn) by Dominik Klein, MIT ([notice](crates/cbh/NOTICE)).
- Piece drawings: Colin M.L. Burnett, CC BY-SA 3.0, as bundled with python-chess.
- Free game set: the [Lichess broadcast database](https://database.lichess.org/#broadcasts), CC BY-SA 4.0, downloaded on request.
- Puzzles: the [Lichess puzzle database](https://database.lichess.org), CC0, downloaded on request.
- Engine: [Stockfish](https://stockfishchess.org), GPLv3, downloaded on request and run as a separate program.
