import json
import math
import shutil
from collections.abc import Callable
from dataclasses import dataclass
from datetime import date
from pathlib import Path

from tools.fyers.answers import FIXED_COLUMNS, ApiError, columns, rows
from tools.fyers.candles import (
    FLAG_DELTA,
    FLAG_GAMMA,
    FLAG_IV,
    FLAG_OI,
    FLAG_PRESENT,
    FLAG_THETA,
    FLAG_VEGA,
    FLAG_VOLUME,
    CandleError,
    CandleFrame,
    CandleHeader,
    Instrument,
    encode,
    paise,
)
from tools.fyers.greeks import GREEK_NAMES, GREEKS, REFUSED
from tools.fyers.ist import day_end, day_start, ist_day
from tools.fyers.ladder import Step
from tools.fyers.masters import Master
from tools.fyers.names import folder_name, index_names, option_parts, roots
from tools.fyers.rawstore import Codec, Raw, relative
from tools.fyers.universe import Stage, exchange_of, stages

CONTRACT_ENDPOINTS = frozenset({"expired", GREEKS, "history-oi"})
GREEK_FLAGS = {
    "iv": FLAG_IV,
    "delta": FLAG_DELTA,
    "gamma": FLAG_GAMMA,
    "theta": FLAG_THETA,
    "vega": FLAG_VEGA,
}
CELL = 12
EMPTY = [0, 0, 0, 0, 0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0]
SOURCE = "fyers"


@dataclass(frozen=True)
class Kept:
    key: str
    endpoint: str
    underlying: str
    expiry: date | None
    symbol: str
    start: int
    end: int


@dataclass(frozen=True)
class Group:
    segment: str
    exchange: str
    name: str
    symbols: frozenset[str]
    underlying: str
    kind: str
    folder: str

    def selects(self, kept: Kept) -> bool:
        if self.underlying:
            return (
                kept.endpoint in CONTRACT_ENDPOINTS
                and kept.underlying == self.underlying
            )
        return kept.endpoint == "history" and kept.symbol in self.symbols

    def path(self, out: Path, step: Step, day: date, suffix: str) -> Path:
        parts = [
            step.name,
            self.segment,
            self.exchange,
            self.folder,
            f"{day:%Y}",
            f"{day}",
        ]
        return out / relative("/".join(p for p in parts if p), f".bin{suffix}")


def parse_key(key: str, step: Step) -> Kept | None:
    parts = key.split("/")
    if parts[0] != step.name or len(parts) < 4:
        return None
    endpoint = parts[1]
    try:
        start, end = (int(n) for n in parts[-1].split("-"))
        if endpoint in CONTRACT_ENDPOINTS and len(parts) == 6:
            return Kept(
                key,
                endpoint,
                parts[2],
                date.fromisoformat(parts[3]),
                parts[4],
                start,
                end,
            )
        if endpoint == "history" and len(parts) == 4:
            return Kept(key, endpoint, "", None, parts[2], start, end)
    except ValueError:
        return None
    return None


def holdings(group: Group) -> str:
    return group.underlying or ", ".join(sorted(group.symbols))


def refuse_shared_folders(found: list[Group]) -> None:
    held: dict[tuple[str, str, str], Group] = {}
    for group in found:
        place = (group.segment, group.exchange, group.folder)
        other = held.setdefault(place, group)
        if other != group:
            raise CandleError(
                f"{'/'.join(place)} would hold both {other.name!r} ({holdings(other)})"
                f" and {group.name!r} ({holdings(group)}); no day file is written"
            )


def stage_groups(
    stage: Stage, indices: dict[str, str], underlyings: dict[str, str]
) -> list[Group]:
    found: list[Group] = []
    if stage.spot_kind == "index":
        for symbol in stage.spots:
            name = indices.get(symbol) or symbol.split(":", 1)[1]
            found.append(
                Group(
                    "INDEX",
                    exchange_of(symbol),
                    name,
                    frozenset({symbol}),
                    "",
                    "index",
                    folder_name(name),
                )
            )
    else:
        for exchange in sorted({exchange_of(s) for s in stage.spots}):
            members = frozenset(s for s in stage.spots if exchange_of(s) == exchange)
            found.append(Group("EQUITY", exchange, "", members, "", "equity", ""))
    for underlying in stage.underlyings:
        name = underlyings.get(underlying) or underlying.split(":", 1)[1]
        found.append(
            Group(
                "FNO",
                exchange_of(underlying),
                name,
                frozenset(),
                underlying,
                "",
                folder_name(name),
            )
        )
    return found


def groups(masters: dict[str, Master], numbers: tuple[int, ...]) -> list[Group]:
    indices, underlyings = index_names(masters), roots(masters)
    every = {
        stage.number: stage_groups(stage, indices, underlyings)
        for stage in stages(masters)
    }
    refuse_shared_folders([group for found in every.values() for group in found])
    return [group for n, found in every.items() if n in numbers for group in found]


def instrument_of(kept: Kept, group: Group) -> Instrument:
    if not group.underlying:
        return Instrument(kept.symbol, group.kind, "", 0, "")
    expiry = kept.expiry.isoformat()
    if kept.symbol.endswith("FUT"):
        return Instrument(kept.symbol, "future", expiry, 0, "")
    parts = option_parts(kept.symbol, group.name, kept.expiry)
    if parts is None:
        return Instrument(kept.symbol, "option", expiry, 0, "")
    return Instrument(kept.symbol, "option", expiry, int(parts[0] * 100), parts[1])


def measure(value: object) -> float | None:
    if isinstance(value, bool) or not isinstance(value, int | float):
        return None
    return float(value) if math.isfinite(value) else None


def count(value: object) -> int | None:
    if isinstance(value, bool) or not isinstance(value, int | float):
        return None
    return int(value) if value >= 0 and value == int(value) else None


def candle_rows(body: dict) -> list[list]:
    named = columns(body)
    missing = [name for name in FIXED_COLUMNS if name not in named]
    if missing:
        raise ApiError(None, f"the answer's columns lack {', '.join(missing)}")
    at = {name: named.index(name) for name in FIXED_COLUMNS}
    oi = named.index("open_interest") if "open_interest" in named else len(named)
    greek_at = {GREEK_NAMES[n]: i for i, n in enumerate(named) if n in GREEK_NAMES}
    found = []
    for row in rows(body):
        try:
            prices = [paise(row[at[name]]) for name in ("open", "high", "low", "close")]
        except CandleError:
            continue
        volume = count(row[at["volume"]])
        interest = count(row[oi]) if len(row) > oi else None
        flags = FLAG_PRESENT | (FLAG_VOLUME if volume is not None else 0)
        flags |= FLAG_OI if interest is not None else 0
        greeks = []
        for name, flag in GREEK_FLAGS.items():
            value = measure(row[greek_at[name]]) if name in greek_at else None
            flags |= flag if value is not None else 0
            greeks.append(value or 0.0)
        stamp = row[at["timestamp"]]
        found.append([stamp, flags, *prices, volume or 0, interest or 0, *greeks])
    return found


def frames_of(
    table: dict[str, dict[int, list]], order: list[str]
) -> tuple[CandleFrame, ...]:
    stamps = sorted({t for candles in table.values() for t in candles})
    built = []
    for sequence, stamp in enumerate(stamps):
        cells = [table[s].get(stamp, EMPTY) for s in order]
        vectors = tuple(tuple(cell[i] for cell in cells) for i in range(CELL))
        built.append(CandleFrame(stamp * 1000, sequence, *vectors))
    return tuple(built)


def readable_rows(
    raw: Raw, item: Kept, say: Callable[[str], None]
) -> list[list] | None:
    text = raw.text(item.key)
    if text is None:
        return None
    try:
        return candle_rows(json.loads(text))
    except (ApiError, ValueError) as error:
        say(f"refused {item.key}: {error}; its candles are not written")
        return None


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


def write_day(path: Path, header: CandleHeader, spilled: Path, codec: Codec) -> None:
    table: dict[str, dict[int, list]] = {item.symbol: {} for item in header.instruments}
    for line in spilled.read_text().splitlines():
        symbol, stamp, *cell = json.loads(line)
        table[symbol].setdefault(stamp, cell)
    order = [item.symbol for item in header.instruments]
    data = encode(header, frames_of(table, order), codec)
    path.parent.mkdir(parents=True, exist_ok=True)
    partial = path.with_name(path.name + ".partial")
    partial.write_bytes(data)
    partial.replace(path)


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
    index = [
        k
        for e in raw.entries()
        if e.get("s") != REFUSED and (k := parse_key(e["key"], step)) is not None
    ]
    written = 0
    for group in groups(masters, numbers):
        kept = [
            k
            for k in index
            if group.selects(k)
            and k.start <= day_end(last)
            and k.end >= day_start(first)
        ]
        answered = {(k.symbol, k.start, k.end) for k in kept if k.endpoint == GREEKS}
        kept = [
            k
            for k in kept
            if k.endpoint != "expired" or (k.symbol, k.start, k.end) not in answered
        ]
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
