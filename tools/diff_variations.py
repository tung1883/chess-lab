"""Compares `lab dump` (main line + variations) with the Python decoder.
Usage: diff_variations.py <cbh2pgn-dir> <cbh> <dump-file>"""
import sys, mmap
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])
import cb_to_sqlite as c, game, header, chess.pgn
db = sys.argv[2][:-4]
handles = {e: open(db + "." + e, "rb") for e in ("cbh", "cbg")}
files = {e: mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) for e, f in handles.items()}
checked = bad = 0
for line in open(sys.argv[3], encoding="utf-8"):
    i, mine = line.rstrip("\n").split("\t")
    i = int(i)
    rec = files["cbh"][46*i:46*(i+1)]
    off = header.get_game_offset(rec)
    not_initial, *_, length = game.get_info_gamelen(files["cbg"], off)
    if not_initial:
        fen, cb, pl = game.decode_start_position(files["cbg"], off)
        g, _ = game.decode(files["cbg"][off+32:off+length], cb, pl, fen=fen)
    else:
        cb, pl = c._classical_start(); cb = [r[:] for r in cb]; pl = [None if p is None else p[:] for p in pl]
        g, _ = game.decode(files["cbg"][off+4:off+length], cb, pl)
    try:
        ref = g.accept(chess.pgn.StringExporter(headers=False, comments=False, variations=True, columns=None))
    except Exception:
        continue
    ref = ref.rsplit(" ", 1)[0] if " " in ref else ""      # drop the result token
    checked += 1
    if ref != mine:
        bad += 1
        if bad <= 5:
            a, b = ref.split(), mine.split()
            k = next((n for n, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            print("record", i, "token", k, "python:", a[k-3:k+4], "rust:", b[k-3:k+4])
print(f"{checked} games with variations compared, {bad} differ")
