"""The valid candle days of D73's fixtures; generate.py imports this module.

Every file is written by tools/fyers' own writers where its `frames` would
write it: candle files (BAR-5) through dayfile.day_bytes, chain files (BAR-6)
through chainfile.encode_chain and dayfile.write_bytes, each path from
groups.Group.path. ``codec`` is the zstd codec of Python 3.14, or a plain one
whose bodies generate.py checks under Python 3.13.
"""

from __future__ import annotations

from dataclasses import replace
from datetime import date, datetime, timedelta, timezone
from pathlib import Path

from tools.fyers.candles import CandleHeader, Instrument, encode
from tools.fyers.chainfile import Candle, ChainFrame, ChainHeader, Side, encode_chain
from tools.fyers.dayfile import day_bytes, frames_of, write_bytes
from tools.fyers.groups import CHAIN, FUTURES, Group
from tools.fyers.ladder import STEPS
from tools.fyers.names import folder_name
from tools.fyers.universe import NIFTY, SENSEX, VIX

IST = timezone(timedelta(hours=5, minutes=30))
MINUTE = STEPS[0]
SOURCE = "fyers"
EVERY = 255
TRADED = 7
SPOT = 3
BITS = (1, 1, 1, 1, 2, 4, 8, 16, 32, 64, 128)
EMPTY = [0, 0, 0, 0, 0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0]
OVERLAP = date(2026, 10, 29)
OVERLAP_MINUTES = (0, 1, 2, 3, 4, 6, 7, 8, 9, 10)
WIDE = date(2024, 3, 28)
SESSION = tuple(range(375))
STOCKS = ("NSE:M&M-EQ", "NSE:RELIANCE-EQ", "NSE:TCS-EQ")


def stamp(day: date, minute: int) -> int:
    opening = datetime(day.year, day.month, day.day, 9, 15, tzinfo=IST)
    return int(opening.timestamp()) + 60 * minute


def masked(flags: int, values: list) -> list:
    kept = [
        v if flags & bit else type(v)(0) for v, bit in zip(values, BITS, strict=True)
    ]
    return [flags, *kept]


def priced(flags: int, opening: int, volume: int, oi: int = 0, greeks=None) -> list:
    rest = list(greeks or (0.0, 0.0, 0.0, 0.0, 0.0))
    prices = [opening, opening + 150, opening - 100, opening + 40]
    return masked(flags, [*prices, volume, oi, *rest])


def index_group(exchange: str, name: str, symbol: str) -> Group:
    return Group(
        "INDEX", exchange, name, frozenset({symbol}), "", "index", folder_name(name)
    )


def chain_group(exchange: str, name: str, symbol: str) -> Group:
    members = frozenset({symbol, VIX})
    return Group(CHAIN, exchange, name, members, symbol, "", folder_name(name))


EQUITY = Group("EQUITY", "NSE", "", frozenset(STOCKS), "", "equity", "")


def write_day(path, header, table, codec) -> None:
    write_bytes(path, day_bytes(header, table, codec))


def write_candles(out, codec, group, segment, day, table, items, version=2) -> Path:
    header = candle_header(group, segment, day, items, version)
    path = replace(group, segment=segment).path(out, MINUTE, day, codec.suffix)
    write_day(path, header, table, codec)
    return path


def write_index(out, codec, group, symbol, day, cells) -> Path:
    items = (Instrument(symbol, "index", "", 0, ""),)
    return write_candles(out, codec, group, "INDEX", day, {symbol: cells}, items)


def spot_cells(day: date, minutes, base: int, step: int, missing=()) -> dict:
    return {
        stamp(day, m): priced(SPOT, base + step * m, 0)
        for m in minutes
        if m not in missing
    }


def side(cells: list[list]) -> Side:
    return Side(*(tuple(cell[i] for cell in cells) for i in range(12)))


def candle(cell: list) -> Candle:
    return Candle(*cell[:6])


def chain_frames(day, minutes, strikes, spot, vix, call, put) -> tuple:
    return tuple(
        ChainFrame(
            stamp(day, m) * 1000,
            sequence,
            candle(spot.get(stamp(day, m), EMPTY)),
            candle(vix.get(stamp(day, m), EMPTY)),
            side([call(m, k) for k in range(len(strikes))]),
            strikes,
            side([put(m, k) for k in range(len(strikes))]),
        )
        for sequence, m in enumerate(minutes)
    )


def overlap_call(m: int, k: int) -> list:
    if (m, k) == (2, 0):
        return list(EMPTY)
    flags = TRADED if k == 4 else EVERY
    greeks = (12.5 + k * 0.25 + m / 64, 0.75 - k * 0.125, 1 / 512, -3.5, 6.25)
    return priced(
        flags,
        9_000 - 2_000 * k + 10 * m,
        75 * (1 + (m + k) % 4),
        50_000 + 1_000 * k + 75 * m,
        greeks,
    )


def overlap_put(m: int, k: int) -> list:
    flags = EVERY
    if (m, k) == (3, 4):
        flags = EVERY & ~4
    if (m, k) == (4, 1):
        flags = EVERY & ~8
    greeks = (13.0 + k * 0.25 - m / 64, -0.25 - k * 0.125, 1 / 512, -3.25, 6.0)
    return priced(
        flags,
        1_000 + 2_000 * k - 10 * m,
        50 * (1 + (m + k) % 3),
        40_000 + 1_000 * k + 50 * m,
        greeks,
    )


def overlap_spot() -> dict:
    return spot_cells(OVERLAP, OVERLAP_MINUTES, 2_420_000, 500)


def overlap_vix() -> dict:
    return spot_cells(OVERLAP, OVERLAP_MINUTES, 1_250, 1, missing=(8,))


def overlap_chain() -> tuple[ChainHeader, tuple[ChainFrame, ...]]:
    day, minutes = OVERLAP, OVERLAP_MINUTES
    strikes = tuple(2_410_000 + 5_000 * k for k in range(5))
    header = ChainHeader(
        MINUTE.name,
        day.isoformat(),
        "NSE",
        "NIFTY",
        "2026-11-03",
        SOURCE,
        NIFTY,
        VIX,
        2_420_000,
    )
    spot, vix = overlap_spot(), overlap_vix()
    return header, chain_frames(
        day, minutes, strikes, spot, vix, overlap_call, overlap_put
    )


def candle_header(group: Group, segment: str, day: date, items, version: int = 2):
    return CandleHeader(
        MINUTE.name,
        day.isoformat(),
        segment,
        group.exchange,
        group.name,
        SOURCE,
        tuple(items),
        version,
    )


def overlap_index() -> tuple[CandleHeader, tuple]:
    group = index_group("NSE", "NIFTY", NIFTY)
    header = candle_header(
        group, "INDEX", OVERLAP, (Instrument(NIFTY, "index", "", 0, ""),)
    )
    return header, frames_of({NIFTY: overlap_spot()}, [NIFTY])


def equity_table(day: date, minutes) -> dict:
    return {
        symbol: {
            stamp(day, m): stock_cell(m, row) for m in minutes if (m, row) != (15, 0)
        }
        for row, symbol in enumerate(STOCKS)
    }


def equity_day(day: date, minutes, version: int) -> tuple[CandleHeader, tuple]:
    items = tuple(Instrument(s, "equity", "", 0, "") for s in STOCKS)
    header = candle_header(EQUITY, "EQUITY", day, items, version)
    return header, frames_of(equity_table(day, minutes), list(STOCKS))


def write_overlap(out: Path, codec) -> list[Path]:
    day, minutes = OVERLAP, OVERLAP_MINUTES
    spot, vix = overlap_spot(), overlap_vix()
    header, frames = overlap_chain()
    chain = chain_group("NSE", "NIFTY", NIFTY)
    path = chain.path(out, MINUTE, day, codec.suffix)
    write_bytes(path, encode_chain(header, frames, codec))
    futures = {
        "NSE:NIFTY26NOVFUT": {
            stamp(day, m): priced(TRADED, 2_431_000 + 400 * m, 1_500, 9_000_000 + m)
            for m in minutes
        },
        "NSE:NIFTY26DECFUT": {
            stamp(day, m): priced(TRADED, 2_446_000 + 400 * m, 300, 1_200_000 + m)
            for m in minutes
            if m not in (3, 7)
        },
    }
    listed = (
        Instrument("NSE:NIFTY26NOVFUT", "future", "2026-11-24", 0, ""),
        Instrument("NSE:NIFTY26DECFUT", "future", "2026-12-29", 0, ""),
    )
    return [
        path,
        write_index(out, codec, index_group("NSE", "NIFTY", NIFTY), NIFTY, day, spot),
        write_index(out, codec, index_group("NSE", "INDIAVIX", VIX), VIX, day, vix),
        write_candles(out, codec, chain, FUTURES, day, futures, listed),
    ]


def near(k: int) -> bool:
    return abs(k - 50) <= 10


def wide_cell(m: int, k: int, depth: int) -> list:
    if not near(k) and m % 15:
        return list(EMPTY)
    delta = 0.5 - (k - 50) / 32
    greeks = (
        13.0 + (k % 8) * 0.25,
        delta if depth > 0 else delta - 1,
        1 / 1024,
        -12.5,
        9.75,
    )
    flags = EVERY if near(k) else TRADED
    opening = 50_000 + max(0, depth * (50 - k)) * 10_000 + (m % 50) * 20
    return priced(
        flags, opening, 20 * (1 + (m + k) % 9), 100_000 + 500 * k + 20 * m, greeks
    )


def write_wide(out: Path, codec) -> list[Path]:
    day = WIDE
    spot = spot_cells(day, SESSION, 7_250_000, 100)
    vix = spot_cells(day, SESSION, 1_400, 1)
    strikes = tuple(7_250_000 + 10_000 * (k - 50) for k in range(101))
    header = ChainHeader(
        MINUTE.name,
        day.isoformat(),
        "BSE",
        "SENSEX",
        "2024-04-05",
        SOURCE,
        SENSEX,
        VIX,
        7_250_000,
    )
    frames = chain_frames(
        day,
        SESSION,
        strikes,
        spot,
        vix,
        lambda m, k: wide_cell(m, k, 1),
        lambda m, k: wide_cell(m, k, -1),
    )
    chain = chain_group("BSE", "SENSEX", SENSEX)
    path = chain.path(out, MINUTE, day, codec.suffix)
    write_bytes(path, encode_chain(header, frames, codec))
    future = "BSE:SENSEX24APRFUT"
    futures = {
        future: {
            stamp(day, m): priced(TRADED, 7_281_000 + 100 * m, 400, 300_000 + m)
            for m in SESSION
        }
    }
    listed = (Instrument(future, "future", "2024-04-26", 0, ""),)
    return [
        path,
        write_index(
            out, codec, index_group("BSE", "SENSEX", SENSEX), SENSEX, day, spot
        ),
        write_index(out, codec, index_group("NSE", "INDIAVIX", VIX), VIX, day, vix),
        write_candles(out, codec, chain, FUTURES, day, futures, listed),
    ]


def write_spot_only(out: Path, codec) -> list[Path]:
    nifty = index_group("NSE", "NIFTY", NIFTY)
    first, second = date(2018, 3, 1), date(2018, 3, 2)
    minutes = range(30)
    return [
        write_index(
            out, codec, nifty, NIFTY, first, spot_cells(first, minutes, 1_050_000, 300)
        ),
        write_index(
            out,
            codec,
            index_group("NSE", "INDIAVIX", VIX),
            VIX,
            first,
            spot_cells(first, minutes, 1_610, 2),
        ),
        write_index(
            out,
            codec,
            nifty,
            NIFTY,
            second,
            spot_cells(second, minutes, 1_045_000, 300),
        ),
    ]


def stock_cell(m: int, row: int) -> list:
    flags = 1 if (m, row) == (20, 2) else SPOT
    return priced(
        flags, (195_000, 298_000, 390_000)[row] + 5 * m, 1_000 * (row + 1) + m
    )


def write_equity(out: Path, codec, day: date, minutes, version: int) -> Path:
    items = tuple(Instrument(s, "equity", "", 0, "") for s in STOCKS)
    table = equity_table(day, minutes)
    return write_candles(out, codec, EQUITY, "EQUITY", day, table, items, version)


def write_unclassified(out: Path, codec) -> Path:
    symbol = "NSE:NIFTY100-INDEX"
    group = index_group("NSE", "NIFTY100", symbol)
    return write_index(
        out, codec, group, symbol, WIDE, spot_cells(WIDE, range(5), 2_300_000, 100)
    )


def write_all(out: Path, codec) -> list[Path]:
    return [
        *write_overlap(out, codec),
        *write_wide(out, codec),
        *write_spot_only(out, codec),
        write_equity(out, codec, WIDE, range(30), 2),
        write_equity(out, codec, date(2024, 3, 27), range(20), 1),
        write_unclassified(out, codec),
    ]


def index_bytes(codec, day: date) -> bytes:
    symbol, group = NIFTY, index_group("NSE", "NIFTY", NIFTY)
    header = candle_header(
        group, "INDEX", day, (Instrument(symbol, "index", "", 0, ""),)
    )
    cells = spot_cells(day, range(5), 2_400_000, 100)
    return encode(header, frames_of({symbol: cells}, [symbol]), codec)


def write_skipped(out: Path, codec) -> list[tuple[Path, str]]:
    folder = out / "1MIN" / "INDEX" / "NSE" / "NIFTY"
    partial = folder / "2026" / f"2026-10-30.bin{codec.suffix}.partial"
    wrong_year = folder / "2025" / f"2026-10-28.bin{codec.suffix}"
    misnamed = folder / "2026" / f"2026-13-01.bin{codec.suffix}"
    stray = folder / "2026" / "notes.txt"
    for path in (partial, wrong_year, misnamed, stray):
        path.parent.mkdir(parents=True, exist_ok=True)
    partial.write_bytes(index_bytes(codec, date(2026, 10, 30)))
    wrong_year.write_bytes(index_bytes(codec, date(2026, 10, 28)))
    misnamed.write_bytes(index_bytes(codec, date(2026, 10, 27)))
    stray.write_text("not a day file\n")
    return [
        (partial, "partial"),
        (wrong_year, "wrong_year"),
        (misnamed, "misnamed"),
        (stray, "misnamed"),
    ]
