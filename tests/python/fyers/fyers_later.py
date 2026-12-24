from datetime import date

from fyers_chains import (
    VIX,
    Plain,
    keep_contract,
    keep_expiries,
    keep_index,
    option_row,
)
from fyers_wide import MASTERS
from fyers_world import FIXTURES, at
from tools.fyers.frames import write_frames
from tools.fyers.ladder import STEPS
from tools.fyers.later import Later
from tools.fyers.masters import parse
from tools.fyers.rawstore import Raw

OCTOBER, NOVEMBER = date(2018, 10, 25), date(2018, 11, 29)
FIRST, SECOND = date(2018, 10, 23), date(2018, 10, 24)
AFTER = date(2018, 11, 30)


def cash_row(token: str, symbol: str) -> str:
    name = symbol.split(":")[1].rsplit("-", 1)[0]
    parts = [f"1010000000{token}", f"{name} LTD", "0", "1", "0.05", "INE", "", ""]
    parts += ["", symbol, "10", "10", token, name, token, "0", "XX", ""]
    return ",".join(parts)


def index_row(token: str, symbol: str, name: str) -> str:
    parts = [f"1010000000{token}", name, "10", "1", "0.05", "", "", "", "", symbol]
    return ",".join([*parts, "10", "10", token, name, token, "0", "XX", ""])


def future_row(token: str, symbol: str, name: str, underlying: str) -> str:
    parts = [f"1011000000{token}", name, "13", "1", "0.05", "", "", "", "1798538400"]
    parts += [symbol, "10", "11", token, name, underlying, "-1.0", "XX"]
    return ",".join([*parts, f"1010000000{underlying}"])


def masters_with(cash: list[str], fno: tuple[str, ...] = ()) -> dict:
    text = {
        name: (FIXTURES / f"master_{name}.csv").read_text().rstrip("\n")
        for name in ("NSE_CM", "NSE_FO")
    }
    return {
        **MASTERS,
        "NSE_CM": parse("\n".join([text["NSE_CM"], *cash])),
        "NSE_FO": parse("\n".join([text["NSE_FO"], *fno])),
    }


def keep_stock(raw: Raw, underlying: str, name: str, cash: str) -> None:
    keep_expiries(raw, underlying, [OCTOBER, NOVEMBER], (OCTOBER, NOVEMBER))
    for day in (FIRST, SECOND, AFTER):
        keep_index(raw, VIX, day, {at(day, 9, 15): 18.0})
        prices = {at(day, 9, 15): 700.0, at(day, 9, 16): 702.0}
        keep_index(raw, cash, day, prices)
    window = (date(2018, 7, 18), OCTOBER)
    days = (FIRST, SECOND)
    for strike in (690, 700, 710):
        for side in ("CE", "PE"):
            rows = [
                option_row(at(d, 9, 15 + n), 20.0 + n) for d in days for n in (0, 1)
            ]
            symbol = f"NSE:{name}18OCT{strike}{side}"
            keep_contract(raw, underlying, OCTOBER, symbol, window, rows)
    rows = [option_row(at(d, 9, 15), 701.0)[:7] for d in days]
    symbol = f"NSE:{name}18OCTFUT"
    keep_contract(raw, underlying, OCTOBER, symbol, window, rows, "expired")


def written(
    out,
    numbers: tuple[int, ...],
    window: tuple[date, date] = (FIRST, AFTER),
    masters: dict | None = None,
    later: Later | None = None,
    into=None,
    say=lambda line: None,
    step=STEPS[0],
) -> int:
    return write_frames(
        Raw(out, Plain()),
        into or out,
        masters or MASTERS,
        numbers,
        step,
        *window,
        Plain(),
        say,
        later=later,
    )


def files_of(root) -> dict[str, bytes]:
    found = (p for p in root.rglob("*.bin") if p.is_file())
    return {p.relative_to(root).as_posix(): p.read_bytes() for p in found}
