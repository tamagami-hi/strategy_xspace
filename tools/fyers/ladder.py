from collections.abc import Callable
from dataclasses import dataclass, replace
from datetime import date, timedelta

from tools.fyers.ist import day_start, days, ist_day

SAFETY_FLOOR = date(1980, 1, 1)
STARTED_WITHIN = {"minute": 7, "day": 7, "month": 32}
INVALID_INPUT = -50
ONE_DAY = timedelta(days=1)


@dataclass(frozen=True)
class Step:
    name: str
    resolution: str
    span_days: int
    unit: str


STEPS = (
    *(
        Step(f"{n}MIN", str(n), 100, "minute")
        for n in (1, 3, 5, 10, 15, 30, 60, 120, 240)
    ),
    Step("1DAY", "1D", 366, "day"),
    Step("1MONTH", "1M", 366, "month"),
)


@dataclass(frozen=True)
class Window:
    start: int
    end: int
    candles: int
    first: int | None
    outside: int = 0


@dataclass(frozen=True)
class Cover:
    step: str
    first: int | None
    last: int | None
    windows: tuple[Window, ...]
    stopped: str


@dataclass(frozen=True)
class Refused:
    code: int | None


Fetch = Callable[[Step, int, int], list[int] | Refused]


def cutoff(step: Step, boundary: int) -> int:
    if step.unit == "minute":
        return boundary - 1
    day = ist_day(boundary)
    if step.unit == "day":
        return day_start(day) - 1
    return day_start(day.replace(day=1)) - 1


def window_start(step: Step, end: int, floor: date) -> int:
    first_day = ist_day(end) - timedelta(days=step.span_days - 1)
    return day_start(max(first_day, floor))


def extended(cover: Cover, start: int, end: int, times: list[int]) -> Cover:
    inside = sorted(t for t in times if start <= t <= end)
    window = Window(
        start,
        end,
        len(inside),
        inside[0] if inside else None,
        len(times) - len(inside),
    )
    if not inside:
        return replace(cover, windows=(*cover.windows, window))
    last = max(cover.last or inside[-1], inside[-1])
    return replace(cover, windows=(*cover.windows, window), first=inside[0], last=last)


def walk(
    step: Step,
    boundary: int,
    fetch: Fetch,
    shortcut: bool = False,
    held: Cover | None = None,
    hint: int | None = None,
) -> Cover:
    floor = day_start(SAFETY_FLOOR)
    cover = held or Cover(step.name, None, None, (), "floor")
    end = cover.windows[-1].start - 1 if cover.windows else cutoff(step, boundary)
    while end >= floor:
        start = window_start(step, end, SAFETY_FLOOR)
        times = fetch(step, start, end)
        if isinstance(times, Refused):
            if oldest(step, start, times, fetch):
                return reach_start(step, start, end, fetch, cover, hint)
            return replace(cover, stopped="refused")
        cover = extended(cover, start, end, times)
        newest = cover.windows[-1]
        if not newest.candles:
            return replace(cover, stopped="empty")
        if shortcut and newest.first > start + STARTED_WITHIN[step.unit] * 86400:
            return replace(cover, stopped="started")
        end = start - 1
    return replace(cover, stopped="floor")


def oldest(step: Step, start: int, refused: Refused, fetch: Fetch) -> bool:
    if refused.code != INVALID_INPUT:
        return False
    older = start - 1
    if older < day_start(SAFETY_FLOOR):
        return True
    behind = fetch(step, window_start(step, older, SAFETY_FLOOR), older)
    return isinstance(behind, Refused) and behind.code == INVALID_INPUT


def reach_start(
    step: Step, low: int, end: int, fetch: Fetch, cover: Cover, hint: int | None
) -> Cover:
    starts = [day_start(d) for d in days(ist_day(low) + ONE_DAY, ist_day(end))]
    newest = len(starts) - 1 if starts and not cover.windows else None
    hinted = starts.index(hint) if hint in starts else newest
    below, above = -1, len(starts)
    while above - below > 1:
        probe = next_probe(below, above, hinted)
        top = starts[above] - 1 if above < len(starts) else end
        times = fetch(step, starts[probe], top)
        if not isinstance(times, Refused):
            cover = extended(cover, starts[probe], top, times)
            above = probe
        elif times.code == INVALID_INPUT:
            below = probe
        else:
            return replace(cover, stopped="refused")
    return replace(cover, stopped="start" if cover.windows else "refused")


def next_probe(below: int, above: int, hinted: int | None) -> int:
    for probe in () if hinted is None else (hinted, hinted - 1):
        if below < probe < above:
            return probe
    return (below + above) // 2


def start_found(cover: Cover) -> int | None:
    if cover.stopped != "start" or not cover.windows:
        return None
    return cover.windows[-1].start


def wants_coarser(finest: Cover, contract: bool) -> bool:
    if finest.stopped == "refused":
        return False
    if contract:
        return finest.first is not None and finest.stopped == "empty"
    return True


def climb(
    steps: tuple[Step, ...],
    boundary: int,
    fetch: Fetch,
    contract: bool,
    held: tuple[Cover, ...] = (),
) -> list[Cover]:
    covers: list[Cover] = []
    for at, step in enumerate(steps):
        if covers and not wants_coarser(covers[0], contract):
            break
        if covers and covers[-1].stopped == "refused":
            break
        kept = held[at] if at < len(held) else None
        if kept is not None and kept.stopped != "refused":
            cover = kept
        else:
            hint = start_found(covers[-1]) if covers else None
            cover = walk(step, boundary, fetch, contract, kept, hint)
        covers.append(cover)
        if cover.first is not None:
            boundary = min(boundary, cover.first)
    return covers
