import shutil
from collections.abc import Callable
from datetime import date
from pathlib import Path

from tools.fyers.candles import CandleError, CandleHeader
from tools.fyers.chain import write_chains
from tools.fyers.dayfile import SOURCE, instrument_of, read_spill, write_day
from tools.fyers.groups import CHAIN, Group, groups
from tools.fyers.ist import MINUTE, ist_day
from tools.fyers.kept import (
    Kept,
    KeptPlaces,
    greeks_held,
    inside,
    preferred,
    spill,
    to_its_end,
)
from tools.fyers.ladder import STEPS, Step
from tools.fyers.later import Later, every_group
from tools.fyers.masters import Master
from tools.fyers.rawstore import Codec, Raw


def before_the_finer(step: Step) -> Callable[[Kept], int | None]:
    if step == STEPS[0]:
        return to_its_end
    seconds = int(step.resolution) * MINUTE
    return lambda item: item.end + 1 - seconds


def write_group(
    raw: Raw,
    out: Path,
    group: Group,
    index: list[Kept],
    step: Step,
    window: tuple[date, date],
    codec: Codec,
    say: Callable[[str], None],
) -> int:
    mine = inside([k for k in index if group.selects(k)], *window)
    kept = preferred(mine, greeks_held(raw, say))
    folder = group.spill_folder(out, step)
    shutil.rmtree(folder, ignore_errors=True)
    until = before_the_finer(step)
    seen = spill(raw, kept, window, folder, say, until=until)
    written = 0
    for spilled in sorted(folder.glob("*.jsonl")) if folder.is_dir() else []:
        day = date.fromisoformat(spilled.stem)
        table = read_spill(spilled)
        listed = tuple(instrument_of(seen[s].item, group) for s in sorted(table))
        header = CandleHeader(
            step.name,
            day.isoformat(),
            group.segment,
            group.exchange,
            group.name,
            SOURCE,
            listed,
        )
        write_day(group.path(out, step, day, codec.suffix), header, table, codec)
        spilled.unlink()
        written += 1
    shutil.rmtree(folder, ignore_errors=True)
    if kept:
        say(
            f"{step.name} {group.segment} {group.exchange} {group.name}: {len(kept)} answers"
        )
    return written


def traded(
    raw: Raw, index: list[Kept], window: tuple[date, date]
) -> tuple[date, date] | None:
    held = [k for k in index if k.expiry is not None and raw.candles(k.key) > 0]
    if not held:
        return None
    first = max(window[0], ist_day(min(k.start for k in held)))
    last = min(window[1], max(k.expiry for k in held))
    return (first, last) if first <= last else None


def named(
    found: list[Group], names: frozenset[str], numbers: tuple[int, ...]
) -> list[Group]:
    if not names:
        return found
    kept = [g for g in found if g.segment == CHAIN and g.name in names]
    for name in sorted(names - {g.name for g in kept}):
        stages = " or ".join(str(n) for n in numbers)
        raise CandleError(f"no F&O underlying of stage {stages} is named {name}")
    return kept


def write_frames(
    raw: Raw,
    out: Path,
    masters: dict[str, Master],
    numbers: tuple[int, ...],
    step: Step,
    first: date,
    last: date,
    codec: Codec,
    say: Callable[[str], None],
    futures_only: bool = False,
    later: Later | None = None,
    names: frozenset[str] = frozenset(),
) -> int:
    places = KeptPlaces(raw, step)
    written = 0
    chosen = (
        groups(masters, numbers)
        if later is None
        else every_group(masters, numbers, later, frozenset(places.spots), say)
    )
    for group in named(chosen, names, numbers):
        index = [item for _, item in group.selected(places)]
        window: tuple[date, date] | None = (first, last)
        if later is not None and group.underlying in later.left:
            window = traded(raw, index, (first, last))
        if window is None:
            say(f"{group.name}: no contract of it has a kept candle from {first}")
            continue
        args = (raw, out, group, index, step, window, codec, say)
        if group.segment == CHAIN:
            written += write_chains(*args, futures_only)
        elif not futures_only:
            written += write_group(*args)
    return written
