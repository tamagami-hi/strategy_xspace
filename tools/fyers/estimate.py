import json
from dataclasses import dataclass
from datetime import date, timedelta
from statistics import mean, median

from tools.fyers.answers import contract_lists, expiry_lists
from tools.fyers.greeks import re_ask_windows
from tools.fyers.ist import days, windows
from tools.fyers.ladder import STEPS
from tools.fyers.limiter import PER_MINUTE
from tools.fyers.masters import Master
from tools.fyers.rawstore import Raw
from tools.fyers.universe import (
    EXPIRED_FROM,
    Stage,
    derivatives,
    exchange_of,
    stages,
    tokens,
)

EXPECTED_MINUTE_FROM = date(2017, 7, 3)
WEEKLY_WITHIN = timedelta(days=35)
WEEKLY_AT_LEAST = 3
COARSER_INTRADAY = len(STEPS) - 3
DAY_AT_LEAST = 2
MONTH_AT_LEAST = 1


@dataclass(frozen=True)
class Count:
    requests: int
    estimated: bool
    detail: str


def spot_windows(today: date) -> int:
    return len(windows(EXPECTED_MINUTE_FROM, today - timedelta(days=1), 100)) + 1


def list_windows(floor: date, today: date) -> list[tuple[date, date]]:
    return windows(floor, today - timedelta(days=1), 366)


def todays(masters: dict[str, Master], underlying: str) -> dict[date, int]:
    by_token = tokens(masters)
    found: dict[date, int] = {}
    for item in derivatives(masters):
        if (
            item.expiry is not None
            and by_token.get(item.underlying_token) == underlying
        ):
            found[item.expiry] = found.get(item.expiry, 0) + 1
    return found


def kept_lists(
    raw: Raw | None, underlying: str, floor: date, today: date
) -> tuple[set[date] | None, dict[date, int]]:
    if raw is None:
        return None, {}
    expiries: set[date] | None = set()
    for first, last in list_windows(floor, today):
        text = raw.text(f"lists/expiries/{underlying}/{first}_{last}")
        if text is None:
            expiries = None
            break
        options, futures = expiry_lists(json.loads(text))
        expiries |= {d for d in (*options, *futures) if d < today}
    counts = {}
    for expiry in expiries or set():
        text = raw.text(f"lists/contracts/{underlying}/{expiry}")
        if text is not None:
            counts[expiry] = sum(map(len, contract_lists(json.loads(text))))
    return expiries, counts


def guessed_contracts(
    masters: dict[str, Master], underlying: str, floor: date, today: date
) -> tuple[int, int] | None:
    listed = todays(masters, underlying)
    if not listed:
        return None
    soon = [d for d in listed if d <= today + WEEKLY_WITHIN]
    span = days(floor, today - timedelta(days=1))
    if len(soon) >= WEEKLY_AT_LEAST:
        expiries = len({d.isocalendar()[:2] for d in span})
    else:
        expiries = len({(d.year, d.month) for d in span})
    return expiries, expiries * int(median(listed.values()))


def underlying_count(masters, raw, underlying: str, today: date) -> Count:
    floor = EXPIRED_FROM.get(exchange_of(underlying))
    lists = len(list_windows(floor, today)) if floor else 0
    active = sum(n for d, n in todays(masters, underlying).items() if d >= today)
    expiries, counts = (
        kept_lists(raw, underlying, floor, today) if floor else (set(), {})
    )
    if expiries is not None and len(counts) == len(expiries):
        total = sum(counts.values())
        return Count(
            lists + len(expiries) + total + active, False, f"{total} contracts listed"
        )
    guess = guessed_contracts(masters, underlying, floor, today)
    if counts:
        listed = (
            len(expiries)
            if expiries is not None
            else (guess[0] if guess else len(counts))
        )
        per = mean(counts.values())
        total = sum(counts.values()) + round(per * (listed - len(counts)))
        detail = f"about {total} contracts, {len(counts)} of {listed} expiries listed"
        return Count(lists + listed + total + active, True, detail)
    if guess is None:
        return Count(lists, True, "contracts unknown until the masters are fetched")
    listed, total = guess
    return Count(lists + listed + total + active, True, f"about {total} contracts")


def stage_count(stage: Stage, masters, raw, today: date) -> Count:
    spots = len(stage.spots) * spot_windows(today)
    parts = [underlying_count(masters, raw, u, today) for u in stage.underlyings]
    total = spots + sum(p.requests for p in parts)
    unknown = sum("unknown" in p.detail for p in parts)
    detail = f"{len(stage.spots)} spots, {len(stage.underlyings)} F&O underlyings"
    if unknown:
        detail += f", {unknown} without a contract count yet"
    return Count(total, any(p.estimated for p in parts) or bool(stage.spots), detail)


def coarser(chosen: tuple[Stage, ...]) -> dict[str, int]:
    instruments = sum(len(s.spots) for s in chosen)
    found = {step.name: instruments for step in STEPS[1 : 1 + COARSER_INTRADAY]}
    return {
        **found,
        "1DAY": instruments * DAY_AT_LEAST,
        "1MONTH": instruments * MONTH_AT_LEAST,
    }


def dry_run(masters: dict[str, Master], raw: Raw | None, today: date) -> str:
    chosen = stages(masters)
    yesterday = today - timedelta(days=1)
    lines = [
        f"Plan to {yesterday}: every instrument FYERS serves, newest first, 1 minute first.",
        "Counts are requests: ~ estimated, >= at least.",
    ]
    total = 0
    for stage in chosen:
        count = stage_count(stage, masters, raw, today)
        total += count.requests
        mark = "~" if count.estimated else ""
        lines.append(
            f"Stage {stage.number} {stage.name}: 1MIN {mark}{count.requests} ({count.detail})"
        )
    steps = coarser(chosen)
    total += sum(steps.values())
    again = greek_re_asks(raw)
    total += again
    lines.append(
        f"Greek re-asks: ~{again} requests (options kept before Greeks were asked)"
    )
    listed = ", ".join(f"{name} >={n}" for name, n in steps.items())
    lines.append(
        f"Stage 5 coarser steps, only before each instrument's finer start: {listed}"
    )
    hours = total / PER_MINUTE / 60
    lines.append(
        f"Total: ~{total} requests, about {hours:.1f} hours at {PER_MINUTE} a minute"
    )
    if not masters:
        lines.append(
            "Stages 2 to 4 need the symbol masters: run python -m tools.fyers masters"
        )
    lines.append("Nothing was called.")
    return "\n".join(lines)


def greek_re_asks(raw: Raw | None) -> int:
    return re_ask_windows(raw) if raw is not None else 0
