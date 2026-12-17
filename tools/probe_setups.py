"""Experiment: do "setups" and pawn structures make sense as opening plans?
Usage: probe_setups.py "<moves to the position>" <file from `lab plans --dump-sample`>"""
import collections
import random
import sys

import chess

moves, sample_file = sys.argv[1].split(), sys.argv[2]
start = chess.Board()
for san in moves:
    start.push_san(san)

games = []  # (result 0/1/2, board at move 10, board at move 12)
for line in open(sample_file, encoding="utf-8"):
    res, sans = line.rstrip("\n").split("\t")
    board, at10, at12 = start.copy(), None, None
    for san in sans.split():
        board.push_san(san)
        if len(board.move_stack) == 20:
            at10 = board.copy(stack=False)
        if len(board.move_stack) == 24:
            at12 = board.copy(stack=False)
    at12 = at12 or (board if len(board.move_stack) >= 22 else None)
    if at10:
        games.append((int(res), at10, at12))

HOME = chess.Board()


def features(board, color):
    """Every piece that is not where it started, plus the castled king."""
    out = set()
    for sq, p in board.piece_map().items():
        if p.color != color or HOME.piece_at(sq) == p:
            continue
        name = chess.square_name(sq)
        if p.piece_type == chess.KING:
            if name[0] in "gh":
                out.add("O-O")
            elif name[0] in "bc":
                out.add("O-O-O")
        else:
            out.add((p.symbol().upper() if p.piece_type != chess.PAWN else "") + name)
    return frozenset(out)


def distance(a, b):
    return 1 - len(a & b) / len(a | b) if a | b else 0.0


def cluster(items, k, seed=1):
    """k-medoids on Jaccard distance, best of several starts."""
    rng = random.Random(seed)
    best = None
    for _ in range(6):
        centres = [rng.choice(items)]
        while len(centres) < k:  # spread the starting points out
            weights = [min(distance(x, c) for c in centres) ** 2 for x in items]
            centres.append(rng.choices(items, weights=weights)[0])
        for _ in range(8):
            groups = [[] for _ in centres]
            for i, x in enumerate(items):
                groups[min(range(k), key=lambda j: distance(x, centres[j]))].append(i)
            new = []
            for j, g in enumerate(groups):
                pool = [items[i] for i in g]
                trial = rng.sample(pool, min(60, len(pool))) if pool else [centres[j]]
                probe = rng.sample(pool, min(200, len(pool)))
                new.append(min(trial, key=lambda c: sum(distance(c, y) for y in probe)))
            if new == centres:
                break
            centres = new
        cost = sum(min(distance(x, c) for c in centres) for x in items)
        if best is None or cost < best[0]:
            best = (cost, centres, groups)
    return best


def score(indexes):
    pts = [(1.0, 0.5, 0.0)[games[i][0]] for i in indexes]
    return 100 * sum(pts) / len(pts)


print(f"=== after '{' '.join(moves) or 'start'}': {len(games)} games, White scores {score(range(len(games))):.0f}%")
for color, side in ((chess.WHITE, "White"), (chess.BLACK, "Black")):
    items = [features(g[1], color) for g in games]
    overall = collections.Counter(f for x in items for f in x)
    cost, centres, groups = cluster(items, 4)
    print(f"-- {side} setups at move 10 (average distance to own setup {cost / len(items):.2f}; 0 = identical, 1 = nothing shared)")
    for g in sorted(groups, key=len, reverse=True):
        count = collections.Counter(f for i in g for f in items[i])
        core = [f for f, n in count.most_common() if n >= 0.7 * len(g)]
        often = [f for f, n in count.most_common() if 0.4 * len(g) <= n < 0.7 * len(g)]
        # what sets this group apart from all games
        marks = sorted(count, key=lambda f: count[f] / len(g) - overall[f] / len(items), reverse=True)[:3]
        print(f"   {100 * len(g) / len(items):3.0f}%  White {score(g):2.0f}%  core: {' '.join(core) or '-':32} often: {' '.join(often) or '-':28} distinctive: {' '.join(marks)}")


def skeleton(board, files="abcdefgh"):
    out = []
    for color in (chess.WHITE, chess.BLACK):
        squares = sorted(chess.square_name(s) for s in board.pieces(chess.PAWN, color) if chess.square_name(s)[0] in files)
        out.append(" ".join(squares))
    return " | ".join(out)


def name(board):
    """A few well-known structures, by rule."""
    w = {chess.square_name(s) for s in board.pieces(chess.PAWN, chess.WHITE)}
    b = {chess.square_name(s) for s in board.pieces(chess.PAWN, chess.BLACK)}
    wf, bf = {s[0] for s in w}, {s[0] for s in b}
    if "d" not in wf and "c" not in bf and "d" in bf:
        return "Maroczy bind" if {"c4", "e4"} <= w else "Open Sicilian"
    if {"c4", "e4"} <= w and "d" not in wf and "d" not in bf:
        return "Maroczy bind"
    if {"d5", "e4"} <= w and {"d6", "e5"} <= b:
        return "King's Indian, closed centre"
    if {"d4", "e5"} <= w and {"d5", "e6"} <= b:
        return "French chain"
    if "d4" in w and "c" not in wf and "e" not in wf and "d5" not in b and "c" not in bf:
        return "Isolated queen's pawn (White)"
    if "d4" in w and "d5" in b and "c" not in wf and "e" not in bf and "c" in bf:
        return "Carlsbad"
    if {"d4", "f4"} <= w and "e3" in w:
        return "Stonewall (White)"
    if {"c4", "e4"} <= w and {"d6", "e6", "a6", "b6"} <= b:
        return "Hedgehog"
    if {"d4", "c4"} <= w and {"d6", "g6"} <= b and "e4" in w:
        return "King's Indian, open centre"
    if {"d5"} <= w and "c5" in b:
        return "Benoni"
    if "d4" in w and "d5" in b:
        return "d4 v d5, tense or symmetrical centre"
    if "e4" in w and "e5" in b:
        return "e4 v e5 centre"
    return "other"


late = [(i, g[2]) for i, g in enumerate(games) if g[2]]
for label, key in (("exact skeleton", skeleton), ("centre pawns c-f only", lambda b: skeleton(b, "cdef")), ("named structure", name)):
    groups = collections.defaultdict(list)
    for i, board in late:
        groups[key(board)].append(i)
    top = sorted(groups.items(), key=lambda kv: -len(kv[1]))[:5]
    covered = sum(len(g) for _, g in top) / len(late)
    print(f"-- pawn structure at move 12, {label}: {len(groups)} different, top 5 cover {covered:.0%}")
    for k, g in top:
        print(f"   {100 * len(g) / len(late):3.0f}%  White {score(g):2.0f}%  {k}")
