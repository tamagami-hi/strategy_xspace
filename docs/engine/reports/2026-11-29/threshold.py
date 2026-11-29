import json
import math
import statistics
from collections import defaultdict
from datetime import date

import numpy as np
import pyarrow.parquet as pq

DAYS = 20
WINDOW = 15
KS = [2, 3, 4, 5]
CHECKS = ["09:30", "09:45", "10:00", "10:30", "11:00", "11:30", "12:00", "13:00", "14:00", "14:30", "15:00"]
FIRST = date(2026, 10, 12)
LAST = date(2026, 11, 27)


def minute_of(hhmm):
    h, m = map(int, hhmm.split(":"))
    return h * 60 + m - (9 * 60 + 15)


def move(before, now):
    if before is None or now is None or before <= 0 or now <= 0:
        return None
    return abs(math.log(now / before))


def load(name):
    rows = pq.read_table(f"/app/data/market/minutes/{name}.parquet", columns=["date", "minute", "atm_iv"]).to_pylist()
    days = defaultdict(list)
    for row in rows:
        days[row["date"]].append((row["minute"], row["atm_iv"]))
    return {d: [v for _, v in sorted(r)] for d, r in days.items() if [m for m, _ in sorted(r)] == list(range(len(r)))}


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


def study(name):
    days = load(name)
    dates = sorted(days)
    per_check = {c: {"spread": [], "level": [], "iv": [], "need": {k: [] for k in KS}} for c in CHECKS}
    by_weekday = defaultdict(list)
    shapes = {}
    for d in dates:
        if d < FIRST or d > LAST:
            continue
        today = days[d]
        minutes = len(today)
        earlier = [days[e] for e in dates if e < d and complete(days[e], minutes)][-DAYS:]
        if len(earlier) < DAYS:
            continue
        shape = profile(earlier, minutes)
        shapes[d] = shape
        for c in CHECKS:
            n = minute_of(c)
            if n >= minutes:
                continue
            moved = [(move(today[m - 1], today[m]), shape[m]) for m in range(1, n)]
            known = [(mv, s) for mv, s in moved if mv is not None]
            expected = sum(s for _, s in known)
            if expected <= 0 or today[n - 1] is None:
                continue
            level = sum(mv for mv, _ in known) / expected
            spread = math.sqrt(sum(s * s for s in shape[n - WINDOW:n]))
            slot = per_check[c]
            slot["spread"].append(spread)
            slot["level"].append(level)
            slot["iv"].append(today[n - 1])
            for k in KS:
                slot["need"][k].append(math.exp(k * level * spread) - 1)
            if c == "11:00":
                by_weekday[d.strftime("%a")].append(level)
    def q(xs, p):
        xs = sorted(xs)
        return xs[min(len(xs) - 1, max(0, round(p * (len(xs) - 1))))]
    table = []
    for c in CHECKS:
        slot = per_check[c]
        if not slot["level"]:
            continue
        iv = statistics.median(slot["iv"])
        row = {
            "time": c,
            "days": len(slot["level"]),
            "normal15_pct": round(100 * (math.exp(statistics.median(slot["spread"])) - 1), 2),
            "L_med": round(statistics.median(slot["level"]), 2),
            "L_p10": round(q(slot["level"], 0.1), 2),
            "L_p90": round(q(slot["level"], 0.9), 2),
            "iv_med_pct": round(100 * iv, 2),
        }
        for k in KS:
            need = slot["need"][k]
            row[f"k{k}_med_pct"] = round(100 * statistics.median(need), 1)
            row[f"k{k}_p10_pct"] = round(100 * q(need, 0.1), 1)
            row[f"k{k}_p90_pct"] = round(100 * q(need, 0.9), 1)
        table.append(row)
    latest = max(shapes)
    shape = shapes[latest]
    normal_minute = {c: round(100 * shape[minute_of(c)], 3) for c in CHECKS + ["15:20", "15:30", "15:39"] if minute_of(c) < len(shape)}
    weekday = {w: [round(statistics.median(v), 2), len(v)] for w, v in sorted(by_weekday.items())}
    return {"table": table, "latest_profile_day": str(latest), "normal_minute_move_pct": normal_minute, "L_at_1100_by_weekday": weekday, "minutes": len(shape)}


print(json.dumps({name: study(name) for name in ["NIFTY", "SENSEX"]}, separators=(",", ":")))
