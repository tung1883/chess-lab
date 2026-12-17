"""Prints the output of `lab structures`."""
import json
import sys

sys.stdout.reconfigure(encoding="utf-8")
d = json.load(open(sys.argv[1], encoding="utf-8"))
print(f"{d['games']} games; {100 - d['other_pct']}% in the groups listed")
for g in d["groups"]:
    print(f"  {g['pct']:3}%  {g['white_score']:4}  {g['name'][:42]:42} W: {' '.join(r['text'] for r in g['white'])} | B: {' '.join(r['text'] for r in g['black'])}")
