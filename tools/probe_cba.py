"""Checks a reading of the .cba layout against every annotated game.
Usage: probe_cba.py <base without extension>"""
import collections
import sys

sys.stdout.reconfigure(encoding="utf-8")
base = sys.argv[1]
cbh = open(base + ".cbh", "rb").read()
cba = open(base + ".cba", "rb").read()

stats = collections.Counter()
types = collections.Counter()
samples = collections.defaultdict(list)
heads = collections.Counter()
for i in range(1, len(cbh) // 46):
    rec = cbh[46 * i:46 * i + 46]
    off = int.from_bytes(rec[5:9], "big")
    if not off or not rec[0] & 1:
        continue
    stats["annotated games"] += 1
    if int.from_bytes(cba[off:off + 3], "big") != i:
        stats["wrong game number"] += 1
        continue
    heads[cba[off + 3:off + 8].hex()] += 1
    count = int.from_bytes(cba[off + 8:off + 10], "big")
    length = int.from_bytes(cba[off + 10:off + 14], "big")
    at, n = off + 14, 0
    while at < off + length:
        pos = int.from_bytes(cba[at:at + 3], "big")
        kind = cba[at + 3]
        size = int.from_bytes(cba[at + 4:at + 6], "big")
        if size < 6 or at + size > off + length:
            stats["bad entry size"] += 1
            break
        data = cba[at + 6:at + size]
        types[kind] += 1
        if len(samples[kind]) < 4:
            samples[kind].append((i, pos, data[:24].hex(" ")))
        at += size
        n += 1
    else:
        stats["blocks that add up exactly"] += 1
        stats["entry count matches"] += n == count - 1
print(dict(stats))
print("fixed header bytes:", heads.most_common(3))
for kind, c in types.most_common(16):
    print(f"type {kind:02x}: {c:>9}  e.g. {samples[kind][:3]}")
