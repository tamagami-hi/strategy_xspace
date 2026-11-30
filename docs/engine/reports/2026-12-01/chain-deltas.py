"""D52 task 1: why chain deltas read unknown, counted by cause on real days.

Read only: opens a replay per day, seeks, reads the chain at a few seconds,
closes the replay. Prints aggregate counts only; no quote leaves the server.

args: list UNDERLYING...            -> the trusted days with their expiry
      count U:DATE[,U:DATE...] HH:MM:SS[,HH:MM:SS...]
"""

from __future__ import annotations

import math
import struct
from collections import Counter
from datetime import date, datetime, time, timedelta, timezone

IST = timezone(timedelta(hours=5, minutes=30))
MS_PER_YEAR = 365.0 * 86_400_000.0
PPB = 1e9
EXCHANGE = {"NIFTY": "NSE", "BANKNIFTY": "NSE", "FINNIFTY": "NSE", "MIDCPNIFTY": "NSE", "SENSEX": "BSE", "BANKEX": "BSE"}


def ms_of(day: str, clock: str) -> int:
    at = datetime.combine(date.fromisoformat(day), time.fromisoformat(clock), IST)
    return int(at.timestamp() * 1000)


def f32(value: float) -> float:
    return struct.unpack("f", struct.pack("f", value))[0]


def ncdf(x: float) -> float:
    return 0.5 * (1.0 + math.erf(x / math.sqrt(2.0)))


def black76(call: bool, forward: float, strike: float, years: float, rate: float, sigma: float):
    discount = math.exp(-rate * years)
    root = sigma * math.sqrt(years)
    d1 = (math.log(forward / strike) + 0.5 * sigma * sigma * years) / root
    d2 = d1 - root
    if call:
        return discount * (forward * ncdf(d1) - strike * ncdf(d2)), discount * ncdf(d1)
    return discount * (strike * ncdf(-d2) - forward * ncdf(-d1)), -discount * ncdf(-d1)


def implied(call: bool, forward: float, strike: float, years: float, rate: float, price: float):
    low, high = 1e-6, 50.0
    if price <= black76(call, forward, strike, years, rate, low)[0]:
        return None
    if price >= black76(call, forward, strike, years, rate, high)[0]:
        return None
    for _ in range(200):
        middle = 0.5 * (low + high)
        if black76(call, forward, strike, years, rate, middle)[0] < price:
            low = middle
        else:
            high = middle
    return 0.5 * (low + high)


def f32_under_intrinsic(call: bool, forward: float, strike: float, years: float, rate: float, mid: float) -> bool:
    s, k, p, r, t = f32(forward / 100), f32(strike / 100), f32(mid / 100), f32(rate), f32(years)
    grow = f32(math.exp(f32(r * t)))
    undiscounted = f32(p * grow)
    fwd = f32(f32(s * grow) * f32(math.exp(f32(-r * t))))
    intrinsic = max(fwd - k, 0.0) if call else max(k - fwd, 0.0)
    return undiscounted <= intrinsic


def distance_band(strike: float, spot: float | None) -> str:
    if spot is None:
        return "spot unknown"
    gap = abs(strike - spot) / spot * 100
    for edge in (1, 2, 5, 10):
        if gap <= edge:
            return f"within {edge}%"
    return "over 10%"


def expiry_ms(sessions: list, underlying: str, expiry: str) -> int | None:
    exchange = EXCHANGE.get(underlying)
    rows = [
        row for row in sessions
        if row["exchange"] == exchange and row["segment"].upper() in ("FO", "F&O", "FNO") and row["effective_from"] <= expiry
    ]
    if not rows:
        return None
    row = max(rows, key=lambda row: row["effective_from"])
    close = row["expiring_index_close"] or row["close"]
    return ms_of(expiry, close if len(close) > 5 else close + ":00")


class Tally:
    def __init__(self) -> None:
        self.causes = Counter()
        self.bands = Counter()
        self.notes = Counter()
        self.known = 0
        self.cells = 0
        self.delta_gap = 0.0
        self.oi = Counter()

    def frame_cause(self, chain: dict, expiry_at: int | None) -> str | None:
        if chain["risk_free_rate_ppb"] is None:
            return "NoRiskFreeRate"
        if chain["forward_paise"] is not None:
            return None
        if expiry_at is None:
            return "NoSession"
        if chain["ts"] >= expiry_at:
            return "Expired"
        return "NoForward"

    def cell(self, chain: dict, strike: int, side: str, cell: dict, frame: str | None, expiry_at: int | None) -> None:
        self.cells += 1
        oi = cell.get("oi")
        self.oi["null" if oi is None else ("zero" if oi == 0 else "positive")] += 1
        call = side == "CE"
        if cell["delta"] is not None:
            self.known += 1
            self.compare(chain, strike, call, cell, expiry_at)
            return
        if cell["iv"] is not None:
            self.causes["delta null, iv known (a NaN)"] += 1
            return
        if frame is not None:
            self.causes[frame] += 1
            return
        bid, ask = cell["bid_paise"], cell["ask_paise"]
        band = distance_band(strike, chain["spot_paise"])
        if bid is None or bid <= 0 or ask is None or ask <= 0 or ask < bid:
            reason = "no bid" if (bid is None or bid <= 0) else ("no ask" if (ask is None or ask <= 0) else "ask under bid")
            self.causes[f"NoQuote: {reason}"] += 1
            self.bands[(f"NoQuote: {reason}", side, band)] += 1
            return
        mid = (bid + ask) / 2
        forward = chain["forward_paise"]
        years = (expiry_at - chain["ts"]) / MS_PER_YEAR
        rate = chain["risk_free_rate_ppb"] / PPB
        discount = math.exp(-rate * years)
        intrinsic = (max(forward - strike, 0) if call else max(strike - forward, 0)) * discount
        bound = (forward if call else strike) * discount
        if mid <= intrinsic:
            self.causes["OutsideBounds: at or under intrinsic"] += 1
            self.bands[("OutsideBounds: at or under intrinsic", side, band)] += 1
            under = intrinsic - mid
            label = "0 to 5 paise" if under < 5 else ("5 to 50 paise" if under < 50 else ("50 paise to 5 rupees" if under < 500 else "over 5 rupees"))
            self.notes[f"under intrinsic by {label}"] += 1
            whole = ask <= intrinsic
            self.notes[f"under intrinsic: {'the ask too is at or under intrinsic' if whole else 'the bid is under and the ask over intrinsic'}"] += 1
            if under < 1:
                self.notes["under intrinsic by less than a paisa (forward is rounded in the answer)"] += 1
            depth = (forward - strike) if call else (strike - forward)
            self.notes[f"under intrinsic, in the money by {'under 1%' if depth < forward * 0.01 else ('1 to 3%' if depth < forward * 0.03 else 'over 3%')} of the forward"] += 1
            return
        if mid >= bound:
            self.causes["OutsideBounds: at or over the upper bound"] += 1
            return
        self.causes["Solver"] += 1
        self.bands[("Solver", side, band)] += 1
        time_value = mid - intrinsic
        self.notes[f"Solver: time value {'under 1 paisa' if time_value < 1 else ('1 to 5 paise' if time_value < 5 else '5 paise or more')}"] += 1
        sigma = implied(call, forward / 100, strike / 100, years, rate, mid / 100)
        self.notes[f"Solver: f64 finds an IV: {sigma is not None}"] += 1
        self.notes[f"Solver: f32 inputs fall at or under intrinsic: {f32_under_intrinsic(call, forward, strike, years, rate, mid)}"] += 1

    def compare(self, chain: dict, strike: int, call: bool, cell: dict, expiry_at: int | None) -> None:
        if expiry_at is None or chain["forward_paise"] is None:
            return
        years = (expiry_at - chain["ts"]) / MS_PER_YEAR
        rate = chain["risk_free_rate_ppb"] / PPB
        _, delta = black76(call, chain["forward_paise"] / 100, strike / 100, years, rate, cell["iv"])
        self.delta_gap = max(self.delta_gap, abs(delta - cell["delta"]))

    def frame(self, chain: dict, expiry_at: int | None) -> None:
        frame = self.frame_cause(chain, expiry_at)
        total_oi = 0
        for row in chain["strikes"]:
            for side, cell in (("CE", row["ce"]), ("PE", row["pe"])):
                if cell is None:
                    self.causes["no cell"] += 1
                    continue
                total_oi += cell.get("oi") or 0
                self.cell(chain, row["strike_paise"], side, cell, frame, expiry_at)
        if total_oi == 0:
            self.notes["frames with no open interest at all"] += 1

    def answer(self) -> dict:
        unknown = self.cells - self.known
        return {
            "cells": self.cells,
            "known_deltas": self.known,
            "unknown_deltas": unknown,
            "by_cause": dict(self.causes.most_common()),
            "by_cause_side_band": {" | ".join(key): count for key, count in sorted(self.bands.items())},
            "notes": dict(sorted(self.notes.items())),
            "oi": dict(self.oi),
            "largest_gap_rust_f32_delta_vs_f64_delta": round(self.delta_gap, 6),
        }


def listed(client, underlyings: list) -> dict:
    found = {}
    for underlying in underlyings:
        days = client.get("/api/v1/market/days", source=f"index:{underlying}")["days"]
        kept = [day for day in days if day["axis_trusted"] and day["seconds"] != 0]
        found[underlying] = [f"{day['date']} exp {day['expiry']} s {day['seconds']}" for day in kept[-25:]]
    return found


def one_day(client, sessions: list, underlying: str, day: str, clocks: list, tally: Tally) -> dict:
    days = client.get("/api/v1/market/days", source=f"index:{underlying}")["days"]
    expiry = next(row["expiry"] for row in days if row["date"] == day)
    expiry_at = expiry_ms(sessions, underlying, expiry)
    opened = client.post("/api/v1/replays", {"date": day, "underlying": underlying})
    replay = opened["replay_id"]
    report = {"expiry": expiry, "expiry_day": expiry == day, "times": {}}
    try:
        client.post(f"/api/v1/replays/{replay}/control", {"action": "seek", "ts": ms_of(day, clocks[-1])})
        own = Tally()
        for clock in clocks:
            chain = client.get(f"/api/v1/replays/{replay}/chain", ts=ms_of(day, clock))
            before = (own.cells, own.known)
            tally.frame(chain, expiry_at)
            own.frame(chain, expiry_at)
            cells, known = own.cells - before[0], own.known - before[1]
            report["times"][clock] = {"strikes": len(chain["strikes"]), "cells": cells, "unknown": cells - known}
        same = client.get("/api/v1/market/chain", underlying=underlying, date=day, time=clocks[0])
        replayed = client.get(f"/api/v1/replays/{replay}/chain", ts=ms_of(day, clocks[0]))
        report["market_route_equals_replay_route"] = same == replayed
        report["counts"] = own.answer()
    finally:
        client.delete(f"/api/v1/replays/{replay}")
    return report


def study(client, args):
    if args[0] == "list":
        return listed(client, args[1:])
    sessions = client.get("/api/v1/admin/sessions")["items"]
    clocks = args[2].split(",")
    tally = Tally()
    days = {}
    for pair in args[1].split(","):
        underlying, day = pair.split(":")
        days[pair] = one_day(client, sessions, underlying, day, clocks, tally)
    return {
        "sessions": [{k: row[k] for k in ("exchange", "segment", "close", "expiring_index_close", "effective_from")} for row in sessions],
        "days": days,
        "total": tally.answer(),
    }
