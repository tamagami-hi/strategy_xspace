from collections.abc import Callable
from dataclasses import dataclass
from datetime import date, timedelta

from tools.fyers.ist import day_start, ist_day

SAFETY_FLOOR = date(1980, 1, 1)
STARTED_WITHIN = {"minute": 7, "day": 7, "month": 32}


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


Fetch = Callable[[Step, int, int], list[int] | None]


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


def walk(
    step: Step,
    boundary: int,
    fetch: Fetch,
    shortcut: bool = False,
    held: Cover | None = None,
) -> Cover:
    floor = day_start(SAFETY_FLOOR)
    windows = list(held.windows) if held else []
    first, last = (held.first, held.last) if held else (None, None)
    end = windows[-1].start - 1 if windows else cutoff(step, boundary)
    while end >= floor:
        start = window_start(step, end, SAFETY_FLOOR)
        times = fetch(step, start, end)
        if times is None:
            return Cover(step.name, first, last, tuple(windows), "refused")
        inside = sorted(t for t in times if start <= t <= end)
        windows.append(
            Window(
                start,
                end,
                len(inside),
                inside[0] if inside else None,
                len(times) - len(inside),
            )
        )
        if not inside:
            return Cover(step.name, first, last, tuple(windows), "empty")
        first = inside[0]
        last = max(last or inside[-1], inside[-1])
        if shortcut and first > start + STARTED_WITHIN[step.unit] * 86400:
            return Cover(step.name, first, last, tuple(windows), "started")
        end = start - 1
    return Cover(step.name, first, last, tuple(windows), "floor")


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
            cover = walk(step, boundary, fetch, shortcut=contract, held=kept)
        covers.append(cover)
        if cover.first is not None:
            boundary = min(boundary, cover.first)
    return covers
