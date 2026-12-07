import json
from pathlib import Path

from tools.fyers.candles import CandleFrame, CandleHeader, Instrument, encode
from tools.fyers.groups import Group
from tools.fyers.kept import Kept
from tools.fyers.names import option_parts
from tools.fyers.rawstore import Codec

CELL = 12
EMPTY = [0, 0, 0, 0, 0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0]
SOURCE = "fyers"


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


def write_bytes(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    partial = path.with_name(path.name + ".partial")
    partial.write_bytes(data)
    partial.replace(path)


def read_spill(spilled: Path) -> dict[str, dict[int, list]]:
    table: dict[str, dict[int, list]] = {}
    for line in spilled.read_text().splitlines():
        symbol, stamp, *cell = json.loads(line)
        table.setdefault(symbol, {}).setdefault(stamp, cell)
    return table


def write_day(
    path: Path,
    header: CandleHeader,
    table: dict[str, dict[int, list]],
    codec: Codec,
) -> None:
    order = [item.symbol for item in header.instruments]
    frames = frames_of({symbol: table[symbol] for symbol in order}, order)
    write_bytes(path, encode(header, frames, codec))
