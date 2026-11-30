CHOSEN = [("atm_iv", 15, 3.0), ("atm_iv", 10, 2.0), ("atm_iv", 5, 2.0), ("atm_iv", 5, 1.5)]
out = {}
for name in ("NIFTY", "SENSEX"):
    spot = load(name, "spot")
    def direction(d, m):
        s = spot.get(d)
        if not s or m < 15 or s[m] is None or s[m - 15] is None:
            return "?"
        return "u" if s[m] > s[m - 15] else "d" if s[m] < s[m - 15] else "="
    for series, window, k in CHOSEN:
        z = score_days(name, series, window)
        out[f"{name} {series} {window}m k{k}"] = [[d, m, direction(d, m)] for d in sorted(z) for m in edges(z[d], k)]
    out[f"{name} straddle rule 5%"] = [[e[1], e[2], direction(e[1], e[2])] for e in EVENTS if e[0] == name and e[3] == 0.05 and e[2] >= SETTLE - 1]
print(json.dumps(out, separators=(",", ":")))
