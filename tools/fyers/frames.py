import json
import shutil
from collections.abc import Callable
from datetime import date
from pathlib import Path

from tools.fyers.candles import CandleHeader, Instrument
from tools.fyers.dayfile import SOURCE, instrument_of, write_day
from tools.fyers.groups import Group, groups
from tools.fyers.ist import ist_day
from tools.fyers.kept import Kept, inside, kept_index, preferred, readable_rows
from tools.fyers.ladder import Step
from tools.fyers.masters import Master
from tools.fyers.rawstore import Codec, Raw, relative


def spill_group(
    raw: Raw,
    group: Group,
    kept: list[Kept],
    window: tuple[date, date],
    spill: Path,
    say: Callable[[str], None],
) -> dict[str, Instrument]:
    first, last = window
    instruments: dict[str, Instrument] = {}
    for item in kept:
        found_rows = readable_rows(raw, item, say)
        if found_rows is None:
            continue
        by_day: dict[date, list] = {}
        for candle in found_rows:
            day = ist_day(candle[0])
            if first <= day <= last:
                by_day.setdefault(day, []).append([item.symbol, *candle])
        for day, found in by_day.items():
            instruments[item.symbol] = instrument_of(item, group)
            path = spill / f"{day}.jsonl"
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("a") as handle:
                handle.write("".join(json.dumps(line) + "\n" for line in found))
    return instruments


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
) -> int:
    index = kept_index(raw, step)
    written = 0
    for group in groups(masters, numbers):
        kept = preferred(inside([k for k in index if group.selects(k)], first, last))
        spill = (
            out
            / "_state"
            / "spill"
            / relative(
                f"{step.name}/{group.segment}/{group.exchange}/{group.folder or 'ALL'}",
                "",
            )
        )
        shutil.rmtree(spill, ignore_errors=True)
        instruments = spill_group(raw, group, kept, (first, last), spill, say)
        for spilled in sorted(spill.glob("*.jsonl")) if spill.is_dir() else []:
            day = date.fromisoformat(spilled.stem)
            names = {json.loads(line)[0] for line in spilled.read_text().splitlines()}
            listed = tuple(instruments[s] for s in sorted(names))
            header = CandleHeader(
                step.name,
                day.isoformat(),
                group.segment,
                group.exchange,
                group.name,
                SOURCE,
                listed,
            )
            write_day(group.path(out, step, day, codec.suffix), header, spilled, codec)
            spilled.unlink()
            written += 1
        shutil.rmtree(spill, ignore_errors=True)
        if kept:
            say(
                f"{step.name} {group.segment} {group.exchange} {group.name}: {len(kept)} answers"
            )
    return written
