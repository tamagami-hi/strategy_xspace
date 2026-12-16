"""The candle replay study of D73's close, run by driver.py's study command.

    ssp_test.sh drive --file tools/teststack/candle_replay.py -- \\
        study candle_replay.py --underlying NIFTY --date 2019-03-01

It opens one FYERS candle day through the app's HTTP API (http-api §7 and §8,
candles-plan §3), steps and plays it, reads its series and its chain, and
checks that no candle shows before its close: the day's first close is a
minute after the open (09:16 or later, so frames are stamped at their closes),
one second before a minute's close the replay still holds the minute before,
and at the close it holds the new one. With --source archive it opens the
same date from the archive, so an overlap day can be compared both ways at the
--times given. It changes nothing but the replay it opens, which it closes. The
answer is JSON: every check with whether it held, the values sampled, and ok
when every check held.
"""

from __future__ import annotations

import argparse
import time
from collections.abc import Callable
from datetime import date, datetime, timedelta, timezone
from itertools import pairwise
from typing import Any

MINUTE_MS = 60_000
SECOND_MS = 1_000
STEP_SECONDS = 60
IST = timezone(timedelta(hours=5, minutes=30))
NO_CHAIN = "no chain file for this day"
CANDLE_ONLY_LINES = ("atm_iv", "ce_iv", "pe_iv", "straddle_vwap", "atm_straddle_vwap")
CHAIN_LINES = ("ce", "pe", "straddle", "atm_straddle")
BAD_REQUEST = 400
FIRST_CLOSE = "09:16"


class Found:
    def __init__(self) -> None:
        self.checks: list[dict] = []

    def check(self, name: str, held: bool, detail: Any = None) -> bool:
        self.checks.append({"check": name, "ok": bool(held), "detail": detail})
        return bool(held)

    def ok(self) -> bool:
        return bool(self.checks) and all(item["ok"] for item in self.checks)


def parse(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="candle_replay.py")
    parser.add_argument("--underlying", required=True, help="NIFTY, SENSEX, M&M …")
    parser.add_argument("--date", required=True, type=date.fromisoformat)
    parser.add_argument("--kind", choices=("index", "stock"), default="index")
    parser.add_argument("--source", choices=("candles", "archive"), default="candles")
    parser.add_argument("--steps", type=int, default=5)
    parser.add_argument("--samples", type=int, default=4)
    parser.add_argument("--play-seconds", type=float, default=5.0)
    parser.add_argument("--speed", type=int, default=60)
    parser.add_argument("--times", default="09:30,11:00,13:00,15:00")
    return parser.parse_args(argv)


def attempt(call: Callable[[], Any]) -> tuple[Any, Any]:
    try:
        return None, call()
    except Exception as error:
        if not hasattr(error, "status"):
            raise
        return error, None


def refused_with(error: Any, status: int, words: str | None = None) -> bool:
    if error is None or error.status != status:
        return False
    return words is None or words in str(error.answer)


def state_of(answer: Any) -> dict:
    return answer.get("state", answer) if isinstance(answer, dict) else {}


def ist_ms(day: date, clock: str) -> int:
    hour, minute, *rest = (int(part) for part in clock.split(":"))
    second = rest[0] if rest else 0
    moment = datetime(day.year, day.month, day.day, hour, minute, second, tzinfo=IST)
    return int(moment.timestamp()) * SECOND_MS


class Replay:
    def __init__(self, client: Any, replay_id: str) -> None:
        self.client, self.path = client, f"/api/v1/replays/{replay_id}"

    def control(self, **body: Any) -> dict:
        return state_of(self.client.post(f"{self.path}/control", body))

    def state(self) -> dict:
        return state_of(self.client.get(self.path))

    def series(self, of: str, strike: int | None = None) -> Any:
        return self.client.get(f"{self.path}/series", of=of, strike_paise=strike)

    def chain(self, ts: int) -> Any:
        return self.client.get(f"{self.path}/chain", ts=ts)

    def close(self) -> None:
        self.client.delete(self.path)


def listed_day(client: Any, args: argparse.Namespace, found: Found) -> dict | None:
    source = f"{args.kind}:{args.underlying}"
    answer = client.get("/api/v1/market/candle-days", source=source)
    days = {row["date"]: row for row in answer.get("days") or []}
    row = days.get(args.date.isoformat())
    found.check("the day is a candle day", row is not None, answer.get("reason"))
    found.check("candle days step a minute", answer.get("step_seconds") == STEP_SECONDS)
    return row


def check_grid(opened: dict, day: date, found: Found) -> None:
    grid = opened.get("grid") or {}
    found.check("the replay is a candle day", opened.get("source") == "candles")
    found.check("its grid steps a minute", grid.get("step_seconds") == STEP_SECONDS)
    first = grid.get("first_ts")
    found.check(
        "its first second is a close",
        first is not None and first % MINUTE_MS == 0,
        first,
    )
    found.check(
        "its first close is a minute after the open, not the candle's start",
        first is not None and first >= ist_ms(day, FIRST_CLOSE),
        first,
    )
    gaps = grid.get("gaps") or []
    whole = all(a % MINUTE_MS == 0 and b % MINUTE_MS == 0 and a <= b for a, b in gaps)
    found.check("its gaps are whole missing minutes", whole, gaps[:5])


def check_line(line: dict, name: str, found: Found) -> list:
    after, closes = line.get("after") or [], line.get("value") or []
    found.check(f"{name}: from candles", line.get("source") == "candles")
    found.check(f"{name}: a minute a step", line.get("step_seconds") == STEP_SECONDS)
    found.check(
        f"{name}: stamped at closes", (line.get("from_ts") or 1) % MINUTE_MS == 0
    )
    rising = all(b > a for a, b in pairwise(after))
    minutes = all(second % STEP_SECONDS == 0 for second in after)
    found.check(f"{name}: one close a minute, rising", rising and minutes)
    fields = ("open", "high", "low", "volume", "oi")
    sized = all(len(line.get(field) or []) == len(closes) for field in fields)
    found.check(f"{name}: OHLC, volume and OI beside each close", sized)
    bars = zip(
        line.get("open") or [],
        line.get("high") or [],
        line.get("low") or [],
        closes,
        strict=False,
    )
    known = [bar for bar in bars if None not in bar]
    ordered = all(low <= min(o, c) and high >= max(o, c) for o, high, low, c in known)
    found.check(f"{name}: low ≤ open, close ≤ high", ordered, len(known))
    return after


def sample_frames(line: dict, wanted: int) -> list[int]:
    closes = line.get("value") or []
    moved = [
        i
        for i in range(1, len(closes))
        if None not in (closes[i - 1], closes[i]) and closes[i] != closes[i - 1]
    ]
    if not moved:
        return []
    spread = max(1, len(moved) // max(1, wanted))
    return moved[::spread][:wanted]


def check_closes(
    replay: Replay, line: dict, frames: list[int], has_chain: bool, found: Found
) -> list:
    start, after, closes = line["from_ts"], line["after"], line["value"]
    seen = []
    for frame in frames:
        close_ms = start + after[frame] * SECOND_MS
        before = replay.control(action="seek", ts=close_ms - SECOND_MS)
        at = replay.control(action="seek", ts=close_ms)
        held = (
            before.get("spot_paise") == closes[frame - 1]
            and at.get("spot_paise") == closes[frame]
        )
        seen.append(
            {
                "close_ts": close_ms,
                "before": before.get("spot_paise"),
                "at": at.get("spot_paise"),
            }
        )
        found.check(f"no candle before its close at {close_ms}", held, seen[-1])
        if has_chain:
            chain = replay.chain(close_ms - SECOND_MS)
            stamp = chain.get("ts") or 0
            found.check(
                f"the chain a second before {close_ms} is the minute before",
                stamp < close_ms,
                stamp,
            )
    return seen


def check_steps(replay: Replay, steps: int, last_ts: int, found: Found) -> None:
    moved = []
    state = replay.state()
    for _ in range(steps):
        was = state.get("ts")
        state = replay.control(action="step")
        moved.append(state.get("ts", 0) - (was or 0))
    whole = all(step == MINUTE_MS or state.get("ts") == last_ts for step in moved)
    found.check("a step moves one minute", whole, moved)


def check_chain(replay: Replay, opened: dict, at_ts: int, found: Found) -> None:
    chain = replay.chain(at_ts)
    found.check("the chain is the candle file's", chain.get("source") == "candles")
    found.check("its IV and delta are FYERS'", chain.get("greeks_source") == "fyers")
    sides = [
        row.get(side) or {}
        for row in chain.get("strikes") or []
        for side in ("ce", "pe")
    ]
    quoteless = all(
        side.get("bid_paise") is None and side.get("ask_paise") is None
        for side in sides
    )
    found.check("no side has a bid or an ask", quoteless, len(sides))
    named = [
        str((row.get(side) or {}).get("key") or "")
        for row in chain.get("strikes") or []
        for side in ("ce", "pe")
    ]
    ends = [
        f":{row.get('strike_paise')}:{side.upper()}"
        for row in chain.get("strikes") or []
        for side in ("ce", "pe")
    ]
    found.check(
        "every side names its key",
        all(
            key.startswith("OPT:") and key.endswith(end)
            for key, end in zip(named, ends)
        ),
        [key for key, end in zip(named, ends) if not key.endswith(end)][:3],
    )
    found.check(
        "the chain is no later than asked",
        (chain.get("ts") or 0) <= at_ts,
        chain.get("ts"),
    )
    strikes = (opened.get("chain") or {}).get("strikes") or []
    held = {row.get("strike_paise") for row in chain.get("strikes") or []}
    found.check("its strikes are the day's axis", held <= set(strikes))


def check_spot_only(replay: Replay, at_ts: int, found: Found) -> None:
    error, _ = attempt(lambda: replay.chain(at_ts))
    found.check(
        "a spot-only day has no chain", refused_with(error, BAD_REQUEST, NO_CHAIN)
    )
    for line in CHAIN_LINES:
        error, _ = attempt(lambda line=line: replay.series(line))
        found.check(
            f"a spot-only day draws no {line}", refused_with(error, BAD_REQUEST)
        )


def check_refusals(replay: Replay, strikes: list, found: Found) -> None:
    strike = strikes[len(strikes) // 2] if strikes else None
    for line in CANDLE_ONLY_LINES:
        error, _ = attempt(lambda line=line: replay.series(line, strike))
        found.check(
            f"{line} is not drawn on a candle day", refused_with(error, BAD_REQUEST)
        )


def check_play(
    replay: Replay, args: argparse.Namespace, grid: dict, found: Found
) -> dict:
    last_ts = grid.get("last_ts") or 0
    was = replay.control(action="seek", ts=grid.get("first_ts") or 0).get("ts", 0)
    replay.control(action="speed", speed=args.speed)
    replay.control(action="play")
    time.sleep(args.play_seconds)
    now = replay.control(action="pause").get("ts", 0)
    found.check(
        "playing moves the clock forward",
        was < now <= last_ts,
        {"from": was, "to": now},
    )
    return {"from": was, "to": now, "speed": args.speed, "seconds": args.play_seconds}


def spot_at(replay: Replay, day: date, times: str) -> list:
    sampled = []
    for clock in filter(None, times.split(",")):
        ts = ist_ms(day, clock.strip())
        error, state = attempt(lambda ts=ts: replay.control(action="seek", ts=ts))
        sampled.append(
            {
                "time": clock.strip(),
                "ts": ts,
                "spot_paise": None if error else state.get("spot_paise"),
            }
        )
    return sampled


def candle_checks(
    replay: Replay,
    opened: dict,
    row: dict | None,
    args: argparse.Namespace,
    found: Found,
) -> dict:
    check_grid(opened, args.date, found)
    grid = opened.get("grid") or {}
    has_chain = bool(row and row.get("chain"))
    found.check(
        "a day without a chain says so",
        has_chain or (opened.get("candles") or {}).get("no_chain") == NO_CHAIN,
    )
    check_steps(replay, args.steps, grid.get("last_ts") or 0, found)
    spot = replay.series("spot")
    check_line(spot, "spot", found)
    if row and row.get("vix"):
        check_line(replay.series("vix"), "vix", found)
    frames = sample_frames(spot, args.samples)
    found.check("the spot moves between closes to sample", bool(frames))
    closes = check_closes(replay, spot, frames, has_chain, found) if frames else []
    probe = (grid.get("first_ts") or 0) + 5 * MINUTE_MS
    if has_chain:
        check_chain(replay, opened, probe, found)
    elif args.kind == "index":
        check_spot_only(replay, probe, found)
    check_refusals(replay, (opened.get("chain") or {}).get("strikes") or [], found)
    return {"closes": closes, "play": check_play(replay, args, grid, found)}


def study(client: Any, argv: list[str]) -> dict:
    args = parse(argv)
    found = Found()
    row = listed_day(client, args, found) if args.source == "candles" else None
    body = {"date": args.date.isoformat(), "underlying": args.underlying}
    if args.source == "candles":
        body["source"] = "candles"
    opened = client.post("/api/v1/replays", body)
    replay = Replay(client, opened["replay_id"])
    try:
        sampled = (
            candle_checks(replay, opened, row, args, found)
            if args.source == "candles"
            else {}
        )
        if args.source == "archive":
            found.check(
                "the day opened from the archive",
                opened.get("source") in (None, "archive"),
            )
        sampled["spot_at"] = spot_at(replay, args.date, args.times)
        found.check(
            "the spot is known at every time asked",
            all(item["spot_paise"] is not None for item in sampled["spot_at"]),
        )
    finally:
        replay.close()
    return {
        "day": {
            "date": args.date.isoformat(),
            "underlying": args.underlying,
            "kind": args.kind,
            "source": args.source,
        },
        "listed": row,
        "grid": opened.get("grid"),
        "candles": opened.get("candles"),
        "sampled": sampled,
        "checks": found.checks,
        "ok": found.ok(),
    }
