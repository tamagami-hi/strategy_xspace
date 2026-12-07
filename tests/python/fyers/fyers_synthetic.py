import json
import random
from dataclasses import dataclass
from datetime import date, timedelta
from pathlib import Path

from tools.fyers.estimate import EXPECTED_MINUTE_FROM, list_windows
from tools.fyers.ist import day_end, day_start, windows
from tools.fyers.ladder import STEPS
from tools.fyers.masters import EQUITY, INDEX
from tools.fyers.universe import EXPIRED_FROM, NIFTY, SENSEX, VIX

PLAN = date(2026, 12, 7)
SESSION = "0915-1530|1815-1915:"
MONTHS = (
    "JAN",
    "FEB",
    "MAR",
    "APR",
    "MAY",
    "JUN",
    "JUL",
    "AUG",
    "SEP",
    "OCT",
    "NOV",
    "DEC",
)
OTHER_INDICES = ("NSE:NIFTYBANK-INDEX", "NSE:FINNIFTY-INDEX")
LIVE_EXPIRIES = (date(2026, 12, 29), date(2027, 1, 26), date(2027, 2, 23))
HOLIDAYS = ("2025-10-02", "2026-01-26", "2026-10-02")
CONTRACT_DAYS = 100


@dataclass(frozen=True)
class Size:
    stocks: int
    expiries: int
    strikes: int
    equities: int
    gaps: int
    errors: int
    coarser_from: date
    odd: float
    seed: int = 7


SMALL = Size(3, 4, 2, 3, 60, 12, date(2016, 1, 1), 0.3)
LARGE = Size(230, 98, 13, 1500, 526_811, 17_472, date(2010, 1, 1), 0.04)


def span(first: date, last: date) -> str:
    return f"{day_start(first)}-{day_end(last)}"


def file_of(key: str) -> str:
    return key.replace(":", "_") + ".json"


def monthly(count: int) -> list[date]:
    found, at = [], date(PLAN.year, PLAN.month, 1) - timedelta(days=1)
    while len(found) < count:
        found.append(at.replace(day=25))
        at = at.replace(day=1) - timedelta(days=1)
    return found


def contracts(stem: str, expiry: date, strikes: int) -> list[str]:
    month = f"{expiry:%y}{MONTHS[expiry.month - 1]}"
    options = [
        f"NSE:{stem}{month}{1000 + 50 * n}{side}"
        for n in range(strikes)
        for side in ("CE", "PE")
    ]
    return [f"NSE:{stem}{month}FUT", *options]


class Writer:
    def __init__(self, out: Path, size: Size) -> None:
        self.out, self.size = out, size
        self.pick = random.Random(size.seed)
        self.state = out / "_state"
        self.state.mkdir(parents=True, exist_ok=True)
        self.checkpoints = (self.state / "checkpoints.jsonl").open("w")
        self.symbols: list[str] = []

    def raw(self, key: str, body: dict) -> str:
        name = file_of(key)
        path = self.out / "_raw" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(body))
        return name

    def kept(self, key: str, candles: int, file: str = "") -> None:
        entry = {"key": key, "file": file or file_of(key), "s": "ok"}
        self.checkpoints.write(json.dumps({**entry, "candles": candles}) + "\n")

    def spot(self, symbol: str, oldest: date) -> None:
        for first, last in windows(oldest, PLAN - timedelta(days=1), CONTRACT_DAYS):
            self.kept(f"1MIN/history/{symbol}/{span(first, last)}", 37_500)
        self.symbols.append(symbol)

    def coarser(self, symbol: str) -> None:
        until = EXPECTED_MINUTE_FROM - timedelta(days=1)
        for step in STEPS[1:]:
            for first, last in windows(self.size.coarser_from, until, step.span_days):
                self.kept(f"{step.name}/history/{symbol}/{span(first, last)}", 100)

    def expiry_lists(self, underlying: str, expiries: list[date]) -> None:
        for first, last in list_windows(EXPIRED_FROM["NSE"], PLAN):
            key = f"lists/expiries/{underlying}/{first}_{last}"
            inside = [d.isoformat() for d in expiries if first <= d <= last]
            dates = {"futures": inside, "options": inside}
            file = self.raw(key, {"s": "ok", "data": {"expiry_dates": dates}})
            self.kept(key, 0, file)

    def contract(self, place: str, symbol: str, first: date, last: date) -> None:
        odd = self.size.odd
        candles = 0 if self.pick.random() < odd / 4 else self.pick.randrange(900, 9000)
        option = symbol.endswith(("CE", "PE"))
        endpoints = ["expired", "expired-greeks"] if option else ["expired"]
        halves = [(first, last)]
        if self.pick.random() < odd:
            halves = [
                (first, first + timedelta(days=49)),
                (first + timedelta(50), last),
            ]
        for endpoint in endpoints:
            for a, b in halves:
                self.kept(f"1MIN/{endpoint}/{place}/{symbol}/{span(a, b)}", candles)
        self.symbols.append(symbol)

    def expiry(self, underlying: str, stem: str, expiry: date) -> None:
        listed = contracts(stem, expiry, self.size.strikes)
        key = f"lists/contracts/{underlying}/{expiry}"
        file = file_of(key)
        if self.pick.random() < self.size.odd:
            body = {"options": listed[1:] + [f"{listed[1]}X"], "futures": listed[:1]}
            file = self.raw(key, {"s": "ok", "data": {"contracts": body}})
            self.kept(key, len(listed) + 1, file)
        else:
            self.kept(key, len(listed), file)
        first = expiry - timedelta(days=CONTRACT_DAYS - 1)
        for symbol in listed:
            self.contract(f"{underlying}/{expiry}", symbol, first, expiry)

    def live(self, underlying: str, stem: str) -> None:
        first = PLAN - timedelta(days=CONTRACT_DAYS)
        for expiry in LIVE_EXPIRIES:
            for symbol in contracts(stem, expiry, self.size.strikes)[:1]:
                window = span(first, PLAN - timedelta(days=1))
                place = f"{underlying}/{expiry}"
                self.kept(f"1MIN/history-oi/{place}/{symbol}/{window}", 4000)

    def underlying(self, underlying: str, stem: str) -> None:
        expiries = monthly(self.size.expiries)
        self.expiry_lists(underlying, expiries)
        for expiry in expiries:
            self.expiry(underlying, stem, expiry)
        self.live(underlying, stem)

    def close(self) -> None:
        self.checkpoints.close()


def stems(size: Size) -> list[str]:
    return [f"STK{n:03d}" for n in range(size.stocks)]


def write_logs(out: Path, size: Size) -> None:
    writer = Writer(out, size)
    for symbol in (NIFTY, SENSEX, VIX, *OTHER_INDICES):
        writer.spot(symbol, EXPECTED_MINUTE_FROM)
        writer.coarser(symbol)
    writer.underlying(NIFTY, "NIFTY")
    for n, stem in enumerate(stems(size)):
        writer.spot(f"NSE:{stem}-EQ", EXPECTED_MINUTE_FROM + timedelta(days=n))
        writer.coarser(f"NSE:{stem}-EQ")
        writer.underlying(f"NSE:{stem}-EQ", stem)
    for n in range(size.equities):
        writer.spot(f"NSE:EQ{n:04d}-EQ", EXPECTED_MINUTE_FROM + timedelta(days=n % 400))
    writer.close()
    write_gaps(out, size, writer.symbols)
    write_errors(out, size, writer.symbols)


def write_gaps(out: Path, size: Size, symbols: list[str]) -> None:
    pick = random.Random(size.seed + 1)
    reference = {"key": f"1MIN/{NIFTY}", "symbol": NIFTY, "step": "1MIN"}
    lines = [{**reference, "missing_days": [], "weekdays_without_candles": HOLIDAYS}]
    for _ in range(size.gaps - 1):
        symbol = pick.choice(symbols)
        day = PLAN - timedelta(days=pick.randrange(1, 3000))
        later = (day + timedelta(days=pick.randrange(1, 9))).isoformat()
        lines.append(
            {
                "key": f"1MIN/{symbol}",
                "symbol": symbol,
                "step": "1MIN",
                "missing_days": [day.isoformat()] if pick.random() < 0.3 else [],
                "missing_minutes": 2,
                "missing": {later: 2},
            }
        )
    with (out / "_state" / "gaps.jsonl").open("w") as log:
        log.writelines(json.dumps(line) + "\n" for line in lines)


def write_errors(out: Path, size: Size, symbols: list[str]) -> None:
    pick = random.Random(size.seed + 2)
    found = []
    for n in range(size.errors):
        symbol = pick.choice(symbols)
        last = PLAN - timedelta(days=pick.randrange(1, 2500))
        window = span(last - timedelta(days=99), last)
        if n % 10 == 0:
            key = f"lists/contracts/NSE:STK000-EQ/{last}"
        elif n % 10 == 1:
            key = f"5MIN/history/{NIFTY}/{window}"
        elif symbol.endswith(("-EQ", "-INDEX")):
            key = f"1MIN/history/{symbol}/{window}"
        else:
            key = f"1MIN/expired-greeks/NSE:STK000-EQ/{last}/{symbol}/{window}"
        found.append({"key": key, "code": -99, "message": "Something went wrong"})
    with (out / "_state" / "errors.jsonl").open("w") as log:
        log.writelines(json.dumps(line) + "\n" for line in found)


def cash_row(n: int, kind: int, symbol: str, stem: str) -> str:
    name = symbol.split(":")[1]
    head = f"10{n},{name},{kind},1,0.05,,{SESSION},2026-12-03,,{symbol}"
    return f"{head},10,10,{n},{stem},{n},0,XX,,,0,0"


def fo_rows(n: int, symbol: str, stem: str, index: bool, strikes: int) -> list[str]:
    found = []
    for expiry in LIVE_EXPIRIES:
        epoch = day_start(expiry) + 54_000
        for m, item in enumerate(contracts(stem, expiry, strikes)):
            future = item.endswith("FUT")
            kind = (11 if future else 14) if index else (13 if future else 15)
            side = "XX" if future else item[-2:]
            head = f"2{n:04d}{expiry:%y%m}{m:03d},{item[4:]},{kind},1,0.05,"
            tail = f"{item},10,11,{m},{stem},{n},1000.0,{side},10{n},,0,0"
            found.append(f"{head},{SESSION},2026-12-03,{epoch},{tail}")
    return found


def write_masters(out: Path, size: Size) -> None:
    folder = out / "_raw" / "masters" / PLAN.isoformat()
    folder.mkdir(parents=True, exist_ok=True)
    spots = [(NIFTY, INDEX, "NIFTY"), (VIX, INDEX, "INDIAVIX")]
    spots += [(s, INDEX, s.split(":")[1].split("-")[0]) for s in OTHER_INDICES]
    spots += [(f"NSE:{s}-EQ", EQUITY, s) for s in stems(size)]
    spots += [(f"NSE:EQ{n:04d}-EQ", EQUITY, f"EQ{n:04d}") for n in range(size.equities)]
    cash = [
        cash_row(n, kind, symbol, stem) for n, (symbol, kind, stem) in enumerate(spots)
    ]
    fo = []
    for n, (symbol, kind, stem) in enumerate(spots):
        if symbol == NIFTY or symbol.startswith("NSE:STK"):
            fo += fo_rows(n, symbol, stem, kind == INDEX, size.strikes)
    (folder / "NSE_CM.csv").write_text("\n".join(cash) + "\n")
    (folder / "NSE_FO.csv").write_text("\n".join(fo) + "\n")
    sensex = f"12100000001,SENSEX,10,1,0.01,,{SESSION},2026-12-03,,{SENSEX}"
    (folder / "BSE_CM.csv").write_text(f"{sensex},12,10,1,SENSEX,1,0,XX,,,0,0\n")
    (folder / "BSE_FO.csv").write_text("")


def write_world(out: Path, size: Size) -> Path:
    write_masters(out, size)
    write_logs(out, size)
    (out / "_state" / "run.json").write_text(json.dumps({"date": PLAN.isoformat()}))
    return out
