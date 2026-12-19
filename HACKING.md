# Developing Chess Lab

## What you need

- Windows with the WebView2 runtime, or macOS, or Linux with the WebKitGTK
  packages listed in `.github/workflows/build.yml`.
- Rust (the version in `rust-toolchain.toml` is picked up by rustup).
- Node 20 or newer.

## Build and test

```powershell
cd app
npm install
npx tauri dev      # while developing
npx tauri build    # installer in target/release/bundle/nsis
```

```powershell
cargo test --workspace
```

`tools/drive_app.mjs` runs an end-to-end check of the running app. Start it with
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`.

## Layout

| Folder | |
| --- | --- |
| `crates/cbh` | Reads `.cbh` databases |
| `crates/store` | Game store and position index |
| `crates/engine` | Talks to Stockfish |
| `crates/analysis` | Plans, structures, review, leaks, puzzles, similar positions |
| `crates/cli` | The `lab` command line tool |
| `app/src` | The interface (Svelte) |
| `app/src-tauri` | The desktop app (Tauri) |
| `tools` | Checks against reference implementations, and app drivers |

## Command line tool

```
lab convert <base.cbh> <out.pgn>      # variations, comments, symbols and arrows
lab index   <base.cbh> <folder>       # game store and position index; a .pgn or .pgn.zst works too
lab lichess <folder>                  # index the free Lichess broadcast games, downloading them
lab link    <base.cbh> <folder>       # connect an old index to the annotations
lab query   <folder> --moves "e4 c5"  # results and next moves
lab plans   <folder> --moves "e4 c5"  # both sides' plans, as JSON
lab structures <folder> --moves "d4"  # games grouped by pawn structure
lab puzzles --index <folder> --count 500 --mode fast   # mine tactics puzzles
lab verify  <base.cbh> <export.db>    # decoder against a cbh2pgn SQLite export
```

`tools/stability.py` compares structure groups across three separate sets of games.

## The decoder

- All 10,546,690 decodable main lines of a 10.5 million game ChessBase database match the Python
  reference; variations match on a sample of 6,953 games (`tools/diff_variations.py`).
- Chess960, "special encoding" and non-encoded records are not decoded.
- Annotations: text, symbols, arrows and coloured squares. The layout was checked
  against all annotated games (`lab check-annotations`); other entry types are
  skipped.
- Indexing it gives 573 million positions in 8.9 GB, built in 90 s.

Do not commit a database, an index or anything copied out of a commercial one.
