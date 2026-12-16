"""E4 T3's days: candle files whose instruments the registry's tests name.

generate.py imports this module and passes it days.py, whose writers, groups
and price model it uses, so every file is written by tools/fyers' own writers
where its `frames` would write it. SIDS/ holds 2026-10-29, the archive's and
the matrix fixtures' date, at 1MIN:

- EQUITY/NSE: M&M, which the matrix fixture's STOCKS day holds too, and INFY,
  which only this file holds, with a BE, an SM and an ST symbol between them,
  series that are no stock's key, as the real EQUITY headers list them.
- FUTURES/NSE/M_M: M&M's futures of 2026-11-24, which the matrix fixture's
  STOCKS day holds too, and of 2027-02-23, which only this file holds. M&M is
  a stock because the day's EQUITY header lists it.
- FUTURES/BSE/INFY: INFY's future of 2026-11-26 on BSE, a stock's futures
  in BSE's folder on a day NSE's folder holds none of INFY's.
- FUTURES/NSE/NIFTYNXT50: an index future the classifier has no row for and
  no EQUITY header lists, so it is neither an index nor a stock.
- CHAIN/NSE/M_M: M&M's options, a stock's, with M&M's cash candle as its spot,
  which a run trades under SID-10's keys (SOPT:NFO:M&M:...).
- CHAIN/NSE/INFY: INFY's options of 2026-11-24, a stock whose tradingsymbol is
  capital letters only, as SID-5 keyed a stock's options; its spot is INFY's
  cash candle with its volume and no open interest, as tools/fyers' chain
  writer keeps a spot.
- FNO/NSE/NIFTY: an all-strike file as written before BAR-6, with NIFTY's
  future of 2026-11-24 and its 24,200 call and put of 2026-11-10.
- FNO/NSE/M_M: M&M's future of 2026-11-24 beside its 3,200 call, a stock's
  option, keyed by its tradingsymbol under SID-10.
"""

from __future__ import annotations

from datetime import date
from pathlib import Path

DAY = date(2026, 10, 29)
MINUTES = (0, 1, 2)
MM = "NSE:M&M-EQ"
INFY = "NSE:INFY-EQ"
OTHER_SERIES = ("NSE:SUZLON-BE", "NSE:ACCENTMIC-SM", "NSE:SRM-ST")
MM_FUTURES = (("NSE:M&M26NOVFUT", "2026-11-24"), ("NSE:M&M27FEBFUT", "2027-02-23"))
NEXT50_FUTURE = ("NSE:NIFTYNXT5026NOVFUT", "2026-11-24")
INFY_BSE_FUTURE = ("BSE:INFY26NOVFUT", "2026-11-26")
FNO_FUTURE = ("NSE:NIFTY26NOVFUT", "2026-11-24")
FNO_OPTIONS = (
    ("NSE:NIFTY26N1024200CE", "2026-11-10", 2_420_000, "CE"),
    ("NSE:NIFTY26N1024200PE", "2026-11-10", 2_420_000, "PE"),
)
MM_STRIKES = (310_000, 320_000, 330_000)
MM_OPTION = ("NSE:M&M26NOV3200CE", "2026-11-24", 320_000, "CE")
INFY_STRIKES = (145_000, 150_000, 155_000)


def cells(days, opening: int, volume: int, oi: int = 0) -> dict:
    return {
        days.stamp(DAY, m): days.priced(days.TRADED, opening + 100 * m, volume, oi)
        for m in MINUTES
    }


def cash(days, opening: int) -> dict:
    return {
        days.stamp(DAY, m): days.priced(days.SPOT, opening + 100 * m, 900)
        for m in MINUTES
    }


def write_equity(out: Path, codec, days) -> Path:
    listed = (MM, *OTHER_SERIES[:1], INFY, *OTHER_SERIES[1:])
    items = tuple(days.Instrument(s, "equity", "", 0, "") for s in listed)
    table = {MM: cells(days, 320_000, 900), INFY: cells(days, 150_000, 700)}
    for at, symbol in enumerate(OTHER_SERIES):
        table[symbol] = cells(days, 5_000 + 1_000 * at, 100)
    return days.write_candles(out, codec, days.EQUITY, "EQUITY", DAY, table, items)


def write_futures(
    out: Path, codec, days, name: str, symbol: str, listed, exchange: str = "NSE"
) -> Path:
    group = days.chain_group(exchange, name, symbol)
    items = tuple(days.Instrument(s, "future", e, 0, "") for s, e in listed)
    table = {s: cells(days, 321_000 + 500 * k, 300, 40_000) for k, (s, _) in enumerate(listed)}
    return days.write_candles(out, codec, group, days.FUTURES, DAY, table, items)


def write_stock_chain(
    out: Path, codec, days, stock: tuple[str, str, dict, tuple[int, ...]]
) -> Path:
    name, symbol, spot, strikes = stock
    header = days.ChainHeader(
        days.MINUTE.name,
        DAY.isoformat(),
        "NSE",
        name,
        "2026-11-24",
        days.SOURCE,
        symbol,
        days.VIX,
        strikes[1],
    )
    vix = days.spot_cells(DAY, MINUTES, 1_250, 1)
    frames = days.chain_frames(
        DAY,
        MINUTES,
        strikes,
        spot,
        vix,
        lambda m, k: days.priced(days.TRADED, 9_000 - 1_000 * k + 10 * m, 75, 5_000),
        lambda m, k: days.priced(days.TRADED, 1_000 + 1_000 * k - 10 * m, 50, 4_000),
    )
    group = days.chain_group("NSE", name, symbol)
    path = group.path(out, days.MINUTE, DAY, codec.suffix)
    days.write_bytes(path, days.encode_chain(header, frames, codec))
    return path


def write_fno(out: Path, codec, days) -> Path:
    group = days.chain_group("NSE", "NIFTY", days.NIFTY)
    future, expiry = FNO_FUTURE
    items = (
        days.Instrument(future, "future", expiry, 0, ""),
        *(days.Instrument(s, "option", e, k, side) for s, e, k, side in FNO_OPTIONS),
    )
    table = {future: cells(days, 2_431_000, 1_500, 9_000_000)}
    for at, (symbol, *_rest) in enumerate(FNO_OPTIONS):
        table[symbol] = cells(days, 9_000 - 8_000 * at, 75, 50_000)
    return days.write_candles(out, codec, group, "FNO", DAY, table, items)


def write_stock_fno(out: Path, codec, days) -> Path:
    group = days.chain_group("NSE", "M&M", MM)
    future, expiry = MM_FUTURES[0]
    option, option_expiry, strike, side = MM_OPTION
    items = (
        days.Instrument(future, "future", expiry, 0, ""),
        days.Instrument(option, "option", option_expiry, strike, side),
    )
    table = {future: cells(days, 321_000, 300, 40_000), option: cells(days, 4_000, 75, 5_000)}
    return days.write_candles(out, codec, group, "FNO", DAY, table, items)


def write_all(out: Path, codec, days) -> list[Path]:
    return [
        write_equity(out, codec, days),
        write_futures(out, codec, days, "M&M", MM, MM_FUTURES),
        write_futures(out, codec, days, "NIFTYNXT50", "", (NEXT50_FUTURE,)),
        write_stock_chain(
            out, codec, days, ("M&M", MM, cash(days, 320_000), MM_STRIKES)
        ),
        write_fno(out, codec, days),
        write_stock_fno(out, codec, days),
        write_stock_chain(
            out, codec, days, ("INFY", INFY, cash(days, 150_000), INFY_STRIKES)
        ),
        write_futures(out, codec, days, "INFY", "", (INFY_BSE_FUTURE,), "BSE"),
    ]
