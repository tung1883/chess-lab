"""Runs the prototype's plan miner on the games `lab plans --dump-sample` wrote, and compares.
Usage: parity_plans.py <plan-explorer dir> "<moves>" <sample file> <lab json file>"""
import ast, collections, json, statistics, sys, chess
# take just mine() and playable() from the prototype server, without starting it
tree = ast.parse(open(sys.argv[1] + "/serve.py", encoding="utf-8").read())
ns = {"chess": chess, "collections": collections, "statistics": statistics, "H": 24}
exec(compile(ast.Module([n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name in ("mine", "playable")], []), "serve", "exec"), ns)
start = chess.Board()
for san in sys.argv[2].split():
    start.push_san(san)
sample = []
for line in open(sys.argv[3], encoding="utf-8"):
    res, moves = line.rstrip("\n").split("\t")
    sample.append((moves.split(), int(res), 0))
ref = ns["mine"](start, sample)
mine = json.loads(open(sys.argv[4], encoding="utf-8").read())
def norm(plans, a, b):
    return {tuple((s[a], s[b]) if isinstance(a, str) else tuple(s["path"]) for s in p["steps"]): p["pct"] for p in plans}
for side in ("white", "black"):
    r = norm(ref[side], 0, 0)
    m = {tuple((s["from"], s["to"]) for s in p["steps"]): p["pct"] for p in mine[side]}
    same = sum(1 for k, v in r.items() if m.get(k) == v)
    print(f"{side}: prototype {len(r)}, lab {len(m)}, identical {same}")
    for k in set(r) ^ set(m):
        print("   only in", "prototype" if k in r else "lab", [chess.square_name(a) + chess.square_name(b) for a, b in k], r.get(k, m.get(k)))
    for k in set(r) & set(m):
        if r[k] != m[k]:
            print("   share differs", [chess.square_name(a) + chess.square_name(b) for a, b in k], "prototype", r[k], "lab", m[k])
