import json
import math
from collections import defaultdict
from datetime import date

import numpy as np
import pyarrow.parquet as pq

DAYS = 20
WINDOW = 15
SETTLE = 5
LAST_ENTRY = 344
TO_1515 = 359
HORIZONS = [5, 15, 30, 60, "15:15"]
KS = [2, 3, 4]
FIRST = date(2026, 10, 12)
LAST = date(2026, 11, 27)
B = 9999
SEED = 20261129
DTE = {"NIFTY": {"2026-10-12": 1, "2026-10-13": 0, "2026-10-14": 5, "2026-10-15": 4, "2026-10-16": 3, "2026-10-19": 0, "2026-10-21": 6, "2026-10-22": 5, "2026-10-23": 4, "2026-10-26": 1, "2026-10-27": 0, "2026-10-28": 6, "2026-10-29": 5, "2026-10-30": 4, "2026-11-02": 1, "2026-11-03": 0, "2026-11-04": 5, "2026-11-05": 4, "2026-11-06": 3, "2026-11-09": 0, "2026-11-11": 6, "2026-11-12": 5, "2026-11-13": 4, "2026-11-16": 1, "2026-11-17": 0, "2026-11-18": 5, "2026-11-19": 4, "2026-11-20": 3, "2026-11-23": 0, "2026-11-25": 6, "2026-11-26": 5, "2026-11-27": 4, "2026-11-08": 1}, "SENSEX": {"2026-10-12": 3, "2026-10-13": 2, "2026-10-14": 1, "2026-10-15": 0, "2026-10-16": 6, "2026-10-19": 3, "2026-10-21": 1, "2026-10-22": 0, "2026-10-23": 6, "2026-10-26": 3, "2026-10-27": 2, "2026-10-28": 1, "2026-10-29": 0, "2026-10-30": 6, "2026-11-02": 3, "2026-11-03": 2, "2026-11-04": 1, "2026-11-05": 0, "2026-11-06": 6, "2026-11-09": 3, "2026-11-11": 1, "2026-11-12": 0, "2026-11-13": 6, "2026-11-16": 3, "2026-11-17": 2, "2026-11-18": 1, "2026-11-19": 0, "2026-11-20": 6, "2026-11-23": 3, "2026-11-25": 1, "2026-11-26": 0, "2026-11-27": 6, "2026-11-08": 4}}


def move(before, now):
    if before is None or now is None or before <= 0 or now <= 0:
        return None
    return abs(math.log(now / before))


def load(name):
    rows = pq.read_table(f"/app/data/market/minutes/{name}.parquet", columns=["date", "minute", "spot", "atm_iv"]).to_pylist()
    days = defaultdict(list)
    for row in rows:
        days[row["date"]].append((row["minute"], row["atm_iv"], row["spot"]))
    out = {}
    for d, r in days.items():
        r.sort()
        if [m for m, _, _ in r] == list(range(len(r))):
            out[d] = ([v for _, v, _ in r], [s for _, _, s in r])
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


def scores(iv, shape):
    z = [None] * len(iv)
    moves = 0.0
    expected = 0.0
    for m in range(len(iv)):
        if m >= 1:
            mv = move(iv[m - 1], iv[m])
            if mv is not None:
                moves += mv
                expected += shape[m]
        if m < SETTLE - 1 or expected <= 0 or iv[m] is None:
            continue
        window = [v for v in iv[max(0, m - WINDOW + 1):m + 1] if v is not None and v > 0]
        spread = math.sqrt(sum(s * s for s in shape[max(0, m - WINDOW + 1):m + 1]))
        level = moves / expected
        if not window or spread <= 0 or level <= 0:
            continue
        z[m] = math.log(iv[m] / min(window)) / (level * spread)
    return z


def outcome(iv, m, h):
    end = TO_1515 if h == "15:15" else m + h
    if end <= m or end >= len(iv) or iv[m] is None or iv[end] is None or iv[m] <= 0 or iv[end] <= 0:
        return None
    return math.log(iv[end] / iv[m])


def study(name, rng):
    days = load(name)
    dates = sorted(days)
    usable = {}
    for d in dates:
        if d < FIRST or d > LAST:
            continue
        iv, spot = days[d]
        minutes = len(iv)
        earlier = [days[e][0] for e in dates if e < d and complete(days[e][0], minutes)][-DAYS:]
        if len(earlier) < DAYS:
            continue
        usable[d] = (iv, spot, scores(iv, profile(earlier, minutes)))
    events = []
    for d, (iv, spot, z) in usable.items():
        for k in KS:
            for m in range(SETTLE - 1, LAST_ENTRY + 1):
                if z[m] is None or z[m] < k or (z[m - 1] is not None and z[m - 1] >= k):
                    continue
                low = min(v for v in iv[max(0, m - WINDOW + 1):m + 1] if v is not None and v > 0)
                direction = None
                if m >= WINDOW and spot[m] is not None and spot[m - WINDOW] is not None:
                    direction = "down" if spot[m] < spot[m - WINDOW] else "up" if spot[m] > spot[m - WINDOW] else None
                events.append({"d": d, "m": m, "k": k, "dir": direction, "rise": math.log(iv[m] / low), "iv": iv[m], "low": low})
    results = []
    for scope in ["all days", "no expiry day"]:
        keep_day = (lambda d: True) if scope == "all days" else (lambda d: DTE[name].get(str(d)) != 0)
        for k in KS:
            for group in ["all", "down", "up"]:
                chosen = [e for e in events if e["k"] == k and keep_day(e["d"]) and (group == "all" or e["dir"] == group)]
                if len(chosen) < 5:
                    continue
                row = {"scope": scope, "k": k, "spot": group, "events": len(chosen), "days": len({e["d"] for e in chosen})}
                for h in HORIZONS:
                    kept = []
                    giveback = []
                    for e in chosen:
                        r = outcome(usable[e["d"]][0], e["m"], h)
                        if r is None:
                            continue
                        pool = np.array([p for p in (outcome(usable[o][0], e["m"], h) for o in usable if o != e["d"] and keep_day(o)) if p is not None])
                        if pool.size == 0:
                            continue
                        kept.append((r, pool))
                        if e["iv"] > e["low"]:
                            giveback.append((e["iv"] - e["iv"] * math.exp(r)) / (e["iv"] - e["low"]))
                    if len(kept) < 5:
                        continue
                    real = np.array([r for r, _ in kept])
                    draws = np.column_stack([pool[rng.integers(0, pool.size, B)] for _, pool in kept])
                    null_medians = np.median(draws, axis=1)
                    observed = float(np.median(real))
                    excess = np.array([r - np.median(pool) for r, pool in kept])
                    row[str(h)] = {
                        "n": len(kept),
                        "iv_median_pct": round(100 * (math.exp(observed) - 1), 2),
                        "random_median_pct": round(100 * (math.exp(float(np.median(null_medians))) - 1), 2),
                        "p_falls_more": round((1 + int((null_medians <= observed).sum())) / (B + 1), 4),
                        "p_rises_more": round((1 + int((null_medians >= observed).sum())) / (B + 1), 4),
                        "share_below_random": round(float((excess < 0).mean()), 2),
                        "giveback_median": round(float(np.median(giveback)), 2) if giveback else None,
                    }
                results.append(row)
    return {"days": len(usable), "first": str(min(usable)), "last": str(max(usable)), "results": results}


rng = np.random.default_rng(SEED)
print(json.dumps({"seed": SEED, "B": B, "NIFTY": study("NIFTY", rng), "SENSEX": study("SENSEX", rng)}, separators=(",", ":")))
