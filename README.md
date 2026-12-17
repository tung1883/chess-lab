# Chess lab

Explorer, plans, game review and leak finder over ChessBase databases.

## Tools
    lab convert <base.cbh> <out.pgn>      # main lines and variations
    lab verify  <base.cbh> <export.db>    # decoder vs a cbh2pgn SQLite export

## Status
- Decoder: all 10,546,690 decodable main lines of Mega Database 2024 match the Python reference;
  variations match on a 6,953-game sample (`tools/diff_variations.py`).
- Not decoded: Chess960, "special encoding" and non-encoded records. Annotations are not read yet.

The CBH layouts and move tables come from cbh2pgn (MIT, see `crates/cbh/NOTICE`).
