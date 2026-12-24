import json
from datetime import date

from fyers_chains import Plain, keep_contract, keep_expiries, option_row
from fyers_wide import MASTERS
from fyers_world import at
from tools.fyers.candles import decode
from tools.fyers.fno import MINUTE, write_fno
from tools.fyers.fnobook import places_of
from tools.fyers.fnorecords import Range
from tools.fyers.kept import KeptPlaces
from tools.fyers.names import roots
from tools.fyers.rawstore import Raw

BANK = "NSE:NIFTYBANK-INDEX"
CRUDE = "MCX:CRUDEOIL"
MON, TUE, WED, THU, FRI = (date(2026, 11, n) for n in (23, 24, 25, 26, 27))
NEAR, FAR, MONTH = date(2026, 11, 26), date(2026, 12, 3), date(2026, 12, 29)
YEAR = Range(date(2026, 1, 1), date(2026, 12, 31))
OCTOBER = date(2026, 10, 27)


class Counted(Raw):
    def __init__(self, out):
        super().__init__(out, Plain())
        self.read = []

    def data(self, file):
        self.read.append(file)
        return super().data(file)


def option(raw, expiry, symbol, stamps, window=None, underlying=BANK, **more):
    price = more.pop("price", 100.0)
    rows = [option_row(stamp, price + n) for n, stamp in enumerate(stamps)]
    span = window or (date(2026, 11, 2), expiry)
    keep_contract(raw, underlying, expiry, symbol, span, rows, **more)


def future(raw, expiry, symbol, stamps, window=None, underlying=BANK, **more):
    price = more.pop("price", 5000.0)
    rows = [option_row(stamp, price + n)[:7] for n, stamp in enumerate(stamps)]
    span = window or (date(2026, 11, 2), expiry)
    endpoint = more.pop("endpoint", "expired")
    keep_contract(raw, underlying, expiry, symbol, span, rows, endpoint)


def bank(out):
    raw = Raw(out, Plain())
    keep_expiries(raw, BANK, [NEAR, FAR], (OCTOBER, NEAR))
    opening = [at(day, 9, 15) for day in (MON, TUE, WED)]
    option(raw, NEAR, "NSE:BANKNIFTY26NOV50000CE", opening)
    option(raw, FAR, "NSE:BANKNIFTY26D0350000PE", [at(TUE, 9, 16), at(FRI, 15, 29)])
    future(raw, NEAR, "NSE:BANKNIFTY26NOVFUT", opening)
    return raw


def fno(out, only=None, into=None, window=YEAR, codec=None, **more):
    said = []
    raw = Counted(out)
    places = KeptPlaces(raw, MINUTE)
    every = places_of(places.underlyings, roots(MASTERS))
    chosen = [place for place in every if only in (None, place.underlying)]
    args = (
        raw,
        out,
        into or out,
        places,
        chosen,
        window,
        codec or Plain(),
        said.append,
    )
    outcome = write_fno(*args, **more)
    return outcome, said, raw.read


def path_of(out, day, place="NSE/BANKNIFTY", segment="FNO"):
    return out / f"1MIN/{segment}/{place}/{day:%Y}/{day}.bin"


def read_day(out, day, place="NSE/BANKNIFTY", segment="FNO"):
    return decode(path_of(out, day, place, segment).read_bytes(), Plain())


def symbols(out, day, **where):
    header, _ = read_day(out, day, **where)
    return [item.symbol.split(":")[1] for item in header.instruments]


def day_files(out):
    return sorted(str(p.relative_to(out)) for p in (out / "1MIN").rglob("*.bin"))


def record(out, place="NSE/BANKNIFTY", year=2026):
    return json.loads((out / f"_state/fno/{place}/{year}.json").read_text())
