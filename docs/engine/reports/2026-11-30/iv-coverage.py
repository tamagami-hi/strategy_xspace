import json
import math
from collections import defaultdict

import numpy as np
import pyarrow.parquet as pq

DAYS = 20
SETTLE = 5
LAST_ENTRY = 345
BEFORE = 10
AFTER = 5
HORIZONS = [15, 30]
VARIANTS = [("atm_iv", w, k) for w in (5, 10, 15) for k in (1.5, 2.0, 2.5, 3.0)] + [("atm_straddle", 15, 2.0), ("atm_straddle", 15, 3.0)]


def move(before, now):
    if before is None or now is None or before <= 0 or now <= 0:
        return None
    return abs(math.log(now / before))


def load(name, column):
    rows = pq.read_table(f"/app/data/market/minutes/{name}.parquet", columns=["date", "minute", column]).to_pylist()
    days = defaultdict(list)
    for row in rows:
        days[str(row["date"])].append((row["minute"], row[column]))
    out = {}
    for d, r in days.items():
        r.sort()
        if [m for m, _ in r] == list(range(len(r))):
            out[d] = [v for _, v in r]
    return out


def complete(values, minutes):
    return len(values) == minutes and all(move(values[m - 1], values[m]) is not None for m in range(1, minutes))


def profile(earlier, minutes):
    points = []
    for m in range(1, minutes):
        mean = sum(move(day[m - 1], day[m]) for day in earlier) / len(earlier)
        if mean > 0:
            points.append((m, math.log(mean)))

    def terms(m):
        a = 2 * math.pi * m / minutes
        return [1.0] + [f(a * k) for k in (1, 2, 3) for f in (math.cos, math.sin)]

    x = np.array([terms(m) for m, _ in points])
    y = np.array([v for _, v in points])
    beta, *_ = np.linalg.lstsq(x, y, rcond=None)
    return [math.exp(float(np.dot(terms(m), beta))) for m in range(minutes)]


def scores(values, shape, window):
    z = [None] * len(values)
    moves = 0.0
    expected = 0.0
    for m in range(len(values)):
        if m >= 1:
            mv = move(values[m - 1], values[m])
            if mv is not None:
                moves += mv
                expected += shape[m]
        if m < SETTLE - 1 or expected <= 0 or values[m] is None:
            continue
        lows = [v for v in values[max(0, m - window + 1):m + 1] if v is not None and v > 0]
        spread = math.sqrt(sum(s * s for s in shape[max(0, m - window + 1):m + 1]))
        level = moves / expected
        if not lows or spread <= 0 or level <= 0:
            continue
        z[m] = math.log(values[m] / min(lows)) / (level * spread)
    return z


def score_days(name, column, window):
    days = load(name, column)
    dates = sorted(days)
    out = {}
    for d in dates:
        values = days[d]
        minutes = len(values)
        earlier = [days[e] for e in dates if e < d and complete(days[e], minutes)][-DAYS:]
        if len(earlier) < DAYS:
            continue
        out[d] = scores(values, profile(earlier, minutes), window)
    return out


def edges(z, k):
    found = []
    for m in range(SETTLE - 1, LAST_ENTRY + 1):
        if z[m] is not None and z[m] >= k and not (m > 0 and z[m - 1] is not None and z[m - 1] >= k):
            found.append(m)
    return found


def change(values, m, h):
    end = m + h
    if end >= len(values) or values[m] is None or values[end] is None or values[m] <= 0 or values[end] <= 0:
        return None
    return math.log(values[end] / values[m])


def outcome(straddle, events, h):
    real, control = [], []
    for d, m in events:
        r = change(straddle[d], m, h)
        pool = [change(straddle[o], m, h) for o in straddle if o != d]
        pool = [p for p in pool if p is not None]
        if r is None or not pool:
            continue
        real.append(r)
        control.append(float(np.mean(pool)))
    if not real:
        return None
    return {"n": len(real), "change_pct": round(100 * (math.exp(float(np.mean(real))) - 1), 2), "random_pct": round(100 * (math.exp(float(np.mean(control))) - 1), 2)}


result = {"window_minutes": [-BEFORE, AFTER], "indices": {}}
for name in ("NIFTY", "SENSEX"):
    straddle = load(name, "atm_straddle")
    cache = {}
    for series, window, _ in VARIANTS:
        if (series, window) not in cache:
            cache[(series, window)] = score_days(name, series, window)
    scored = set(cache[("atm_iv", 15)])
    mine = [e for e in EVENTS if e[0] == name and e[1] in scored and e[2] >= SETTLE - 1]
    block = {"scored_days": len(scored), "rules": {}, "variants": {}}
    for rise in (0.03, 0.05, 0.08):
        chosen = [e for e in mine if e[3] == rise]
        block["rules"][str(rise)] = {"events": len(chosen), "days": len({e[1] for e in chosen})}
    for series, window, k in VARIANTS:
        key = f"{series} {window}m k{k}"
        z = cache[(series, window)]
        fired = {d: edges(z[d], k) for d in z}
        total = sum(len(v) for v in fired.values())
        row = {"events": total, "days": sum(1 for v in fired.values() if v), "rules": {}}
        for rise in (0.03, 0.05, 0.08):
            chosen = [e for e in mine if e[3] == rise]
            caught = [e for e in chosen if any(e[2] - BEFORE <= m <= e[2] + AFTER for m in fired.get(e[1], []))]
            early = [e for e in chosen if any(e[2] - BEFORE <= m <= e[2] for m in fired.get(e[1], []))]
            missed = [e for e in chosen if e not in caught]
            entry = {"caught": len(caught), "caught_by_then": len(early), "of": len(chosen)}
            if rise == 0.05:
                entry["missed"] = [[e[1], e[2], e[4], e[5], round(max((z[e[1]][m] for m in range(max(0, e[2] - BEFORE), min(len(z[e[1]]), e[2] + AFTER + 1)) if z[e[1]][m] is not None), default=float("nan")), 2)] for e in missed]
                for h in HORIZONS:
                    entry[f"caught_after_{h}m"] = outcome(straddle, [(e[1], e[2]) for e in caught], h)
                    entry[f"missed_after_{h}m"] = outcome(straddle, [(e[1], e[2]) for e in missed], h)
            row["rules"][str(rise)] = entry
        near = sum(1 for d, ms in fired.items() for m in ms if any(e[1] == d and e[3] == 0.05 and abs(e[2] - m) <= BEFORE for e in mine))
        row["with_a_5pct_rule_event_near"] = near
        for h in HORIZONS:
            row[f"all_after_{h}m"] = outcome(straddle, [(d, m) for d, ms in fired.items() for m in ms], h)
        block["variants"][key] = row
    result["indices"][name] = block
print(json.dumps(result, separators=(",", ":")))
