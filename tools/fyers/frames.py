import shutil
from collections.abc import Callable
from datetime import date
from pathlib import Path

from tools.fyers.candles import CandleError, CandleHeader
from tools.fyers.chain import write_chains
from tools.fyers.dayfile import SOURCE, day_bytes, instrument_of, read_spill
from tools.fyers.groups import CHAIN, Group, groups
from tools.fyers.ist import MINUTE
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
from tools.fyers.leftrecords import record_for
from tools.fyers.masters import Master
from tools.fyers.ownfiles import OwnFiles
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
    files: OwnFiles,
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
        path = group.path(out, step, day, files.codec.suffix)
        written += files.write(path, day_bytes(header, table, files.codec))
        spilled.unlink()
    shutil.rmtree(folder, ignore_errors=True)
    if kept:
        say(
            f"{step.name} {group.segment} {group.exchange} {group.name}: {len(kept)} answers"
        )
    return written


def write_left(
    raw: Raw,
    out: Path,
    group: Group,
    index: list[Kept],
    step: Step,
    asked: tuple[date, date],
    files: OwnFiles,
    say: Callable[[str], None],
    futures_only: bool,
) -> int:
    name = f"{step.name} {group.segment} {group.exchange} {group.name}"
    suffix = files.codec.suffix
    record = record_for(raw, out, group, index, step, asked, suffix, say)
    if record is None:
        say(f"{name}: no contract has a kept candle from {asked[0]} to {asked[1]}")
        return 0
    held = None if futures_only else record.current()
    if held is not None:
        say(f"{name}: {held} day files were up to date")
        return 0
    args = (raw, out, group, index, step, record.window, files, say)
    written = write_chains(*args, futures_only)
    if not futures_only:
        record.keep()
    return written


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


def chosen_groups(
    masters: dict[str, Master],
    numbers: tuple[int, ...],
    later: Later | None,
    names: frozenset[str],
    places: KeptPlaces,
    say: Callable[[str], None],
) -> list[Group]:
    chosen = (
        groups(masters, numbers)
        if later is None
        else every_group(masters, numbers, later, frozenset(places.spots), say)
    )
    return named(chosen, names, numbers)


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
    files: OwnFiles | None = None,
) -> int:
    files = files or OwnFiles(codec)
    places = KeptPlaces(raw, step)
    written = 0
    for group in chosen_groups(masters, numbers, later, names, places, say):
        index = [item for _, item in group.selected(places)]
        args = (raw, out, group, index, step, (first, last), files, say)
        if later is not None and group.underlying in later.left:
            written += write_left(*args, futures_only)
        elif group.segment == CHAIN:
            written += write_chains(*args, futures_only)
        elif not futures_only:
            written += write_group(*args)
    return written
