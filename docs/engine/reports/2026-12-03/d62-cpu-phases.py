import json, sys
def load(path):
    rows = []
    for line in open(path):
        parts = line.split()
        if len(parts) == 3:
            rows.append((float(parts[0]), int(parts[2])))
    return rows
def usage(rows, a, b):
    inside = [r for r in rows if a <= r[0] <= b]
    before = [r for r in rows if r[0] <= a]
    after = [r for r in rows if r[0] >= b]
    if not before or not after:
        return None
    s, e = before[-1], after[0]
    return {"cpu_s": (e[1] - s[1]) / 1e6, "wall_s": e[0] - s[0], "cores": (e[1] - s[1]) / 1e6 / (e[0] - s[0])}
for name in sys.argv[1:]:
    bench = json.load(open(f"tmp/bench_{name}.json"))
    rows = load(f"tmp/cpu_{name}.txt")
    m = bench["marks"]
    print(name, {phase: usage(rows, m[f"{phase}_start"], m[f"{phase}_end"]) for phase in ("open", "step", "seek", "play")})
