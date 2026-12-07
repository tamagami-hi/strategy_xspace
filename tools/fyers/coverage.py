from datetime import date

from tools.fyers.gaps import missing_by_day, runs, weekdays_without
from tools.fyers.greeks import EXPIRED_ENDPOINTS
from tools.fyers.ist import in_session, ist_day
from tools.fyers.ladder import Cover, Step, Window, cutoff, wants_coarser

SPOT_ENDPOINTS = frozenset({"history"})
LIVE_ENDPOINTS = frozenset({"history-oi"})


def gap_entry(
    symbol: str,
    kind: str,
    step: str,
    times: list[int],
    reference: frozenset[date] | None,
) -> dict:
    first, last = ist_day(min(times)), ist_day(max(times))
    own = {ist_day(t) for t in times if step != "1MIN" or in_session(t)}
    days = own if reference is None else {d for d in reference if first <= d <= last}
    entry = {
        "key": f"{step}/{symbol}",
        "symbol": symbol,
        "step": step,
        "from": first.isoformat(),
        "to": last.isoformat(),
        "missing_days": sorted(d.isoformat() for d in days - own),
    }
    if reference is None:
        unknown = weekdays_without(own, first, last)
        entry["weekdays_without_candles"] = [d.isoformat() for d in unknown]
    if step != "1MIN":
        return entry
    found = missing_by_day(times, days & own)
    entry["missing_minutes"] = sum(len(m) for m in found.values())
    if kind == "option":
        entry["missing"] = {day: len(minutes) for day, minutes in found.items()}
    else:
        entry["missing"] = {day: runs(minutes) for day, minutes in found.items()}
    return entry


def cover_record(cover: Cover) -> dict:
    return {
        "step": cover.step,
        "first": cover.first,
        "last": cover.last,
        "stopped": cover.stopped,
        "windows": [
            [w.start, w.end, w.candles, w.first, w.outside] for w in cover.windows
        ],
    }


def coverage_record(
    symbol: str, kind: str, endpoint: str, covers: list[Cover], gaps: list[dict]
) -> dict:
    return {
        "symbol": symbol,
        "kind": kind,
        "endpoint": endpoint,
        "steps": [cover_record(cover) for cover in covers],
        "gaps": {
            entry["step"]: {k: v for k, v in entry.items() if k != "missing"}
            for entry in gaps
        },
        "gaps_unchecked": [c.step for c in covers if c.step not in ("1MIN", "1DAY")],
    }


def cover_of(record: dict) -> Cover:
    return Cover(
        record["step"],
        record["first"],
        record["last"],
        tuple(Window(*window) for window in record["windows"]),
        record["stopped"],
    )


def covered(
    record: dict | None,
    endpoint: str,
    boundary: int,
    steps: tuple[Step, ...],
    contract: bool,
) -> list[Cover] | None:
    if record is None or record.get("endpoint") != endpoint:
        return None
    try:
        covers = [cover_of(cover) for cover in record["steps"]]
    except (KeyError, TypeError):
        return None
    if not covers or not covers[0].windows:
        return None
    if covers[0].windows[0].end != cutoff(steps[0], boundary):
        return None
    wanted = steps if wants_coarser(covers[0], contract) else steps[:1]
    held = covers[: len(wanted)]
    if [cover.step for cover in held] != [step.name for step in wanted[: len(held)]]:
        return None
    return None if any(cover.stopped == "refused" for cover in held[:-1]) else held


def walked_on(place: str, day: date) -> frozenset[str] | None:
    if not place:
        return SPOT_ENDPOINTS
    try:
        expiry = date.fromisoformat(place.rsplit("/", 1)[-1])
    except ValueError:
        return None
    return LIVE_ENDPOINTS if expiry > day else EXPIRED_ENDPOINTS
