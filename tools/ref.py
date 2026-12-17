"""Reference output from the (turn-fixed) Python decoder. Usage: ref.py <cbh2pgn-dir> <cbh> <record>..."""
import sys, mmap, sqlite3, hashlib
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1]); sys.stdout.reconfigure(encoding="utf-8")
import cb_to_sqlite as c, game, header, player, chess.pgn
db = sys.argv[2][:-4]
handles = {e: open(db + "." + e, "rb") for e in ("cbh", "cbg", "cbp")}
files = {e: mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) for e, f in handles.items()}
for i in map(int, sys.argv[3:]):
    rec = files["cbh"][46*i:46*(i+1)]
    off = header.get_game_offset(rec)
    not_initial, *_, length = game.get_info_gamelen(files["cbg"], off)
    if not_initial:
        fen, cb, pl = game.decode_start_position(files["cbg"], off)
        g, err = game.decode(files["cbg"][off+32:off+length], cb, pl, fen=fen)
    else:
        cb, pl = c._classical_start(); cb = [r[:] for r in cb]; pl = [None if p is None else p[:] for p in pl]
        g, err = game.decode(files["cbg"][off+4:off+length], cb, pl)
    try:
        print(i, repr(err)[-80:], player.get_name(files["cbp"], header.get_whiteplayer_offset(rec)), header.get_yymmdd(rec), str(g.mainline())[-160:], sep=" | ")
    except Exception as e:
        print(i, "python cannot print:", type(e).__name__, str(e)[:100])
