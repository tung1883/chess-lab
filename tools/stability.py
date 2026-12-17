"""Are structure groups a property of the position, or of the games sampled?
Runs `lab structures` on three disjoint sets of games and compares. Usage:
    stability.py <lab.exe> <index> [--sample N]"""
import itertools
import json
import statistics
import subprocess
import sys

lab, index = sys.argv[1], sys.argv[2]
sample = sys.argv[sys.argv.index("--sample") + 1] if "--sample" in sys.argv else "4000"
PARTS = 3
POSITIONS = ["d4", "e4 c5", "e4 e5", "d4 Nf6 c4 g6", "e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 a6", "d4 d5 c4 e6"]

everything = {"share": [], "score": [], "routes": [], "top": []}
for moves in POSITIONS:
    runs = []
    for part in range(PARTS):
        out = subprocess.run([lab, "structures", index, "--moves", moves, "--part", str(part), "--parts", str(PARTS), "--sample", sample],
                             capture_output=True, encoding="utf-8", check=True).stdout
        runs.append({g["name"]: g for g in json.loads(out)["groups"]})
    common = set.intersection(*(set(r) for r in runs))
    share = [max(r[n]["pct"] for r in runs) - min(r[n]["pct"] for r in runs) for n in common]
    score = [max(r[n]["white_score"] for r in runs) - min(r[n]["white_score"] for r in runs) for n in common]
    routes = []
    for name in common:
        for side in ("white", "black"):
            for a, b in itertools.combinations(runs, 2):
                x, y = ({r["text"] for r in run[name][side]} for run in (a, b))
                if x | y:
                    routes.append(len(x & y) / len(x | y))
    top5 = [set(list(r)[:5]) for r in runs]
    agree = len(set.intersection(*top5))
    print(f"{moves:42} groups in all 3 sets: {len(common)}; top-5 shared: {agree}/5; share moves by up to {max(share)} points; "
          f"White score by up to {max(score):.1f}; listed moves agree {100 * statistics.mean(routes):.0f}%")
    everything["share"] += share
    everything["score"] += score
    everything["routes"] += routes
    everything["top"].append(agree)

print(f"\nsample {sample} per set: share spread median {statistics.median(everything['share'])} max {max(everything['share'])} points; "
      f"score spread median {statistics.median(everything['score']):.1f} max {max(everything['score']):.1f}; "
      f"listed moves agree {100 * statistics.mean(everything['routes']):.0f}%; top-5 shared {statistics.mean(everything['top']):.1f}/5")
