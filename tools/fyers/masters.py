import csv
import io
from dataclasses import dataclass
from datetime import date
from decimal import Decimal, InvalidOperation
from pathlib import Path

from tools.fyers.ist import ist_day

BASE = "https://public.fyers.in/sym_details"
MCX = "MCX_COM"
NAMES = ("NSE_CM", "BSE_CM", "NSE_FO", "BSE_FO", MCX)
WIDTH = 18
EQUITY, INDEX = 0, 10
FUTIDX, FUTSTK, OPTIDX, OPTSTK = 11, 13, 14, 15
FUTURES = frozenset({FUTIDX, FUTSTK})
OPTIONS = frozenset({OPTIDX, OPTSTK})


def url_of(name: str) -> str:
    return f"{BASE}/{name}.csv"


@dataclass(frozen=True)
class Listing:
    token: str
    kind: int
    expiry: date | None
    symbol: str
    underlying: str
    strike: Decimal | None
    side: str
    underlying_token: str


@dataclass(frozen=True)
class Master:
    listings: tuple[Listing, ...]
    skipped: int


def expiry_of(text: str) -> date | None:
    value = text.strip()
    if value.isdigit() and int(value) > 0:
        return ist_day(int(value))
    try:
        return date.fromisoformat(value)
    except ValueError:
        return None


def strike_of(text: str) -> Decimal | None:
    try:
        value = Decimal(text.strip())
    except InvalidOperation:
        return None
    return value if value.is_finite() and value > 0 else None


def listing_of(row: list[str]) -> Listing | None:
    if len(row) < WIDTH or not row[2].strip().lstrip("-").isdigit():
        return None
    symbol = row[9].strip()
    if ":" not in symbol:
        return None
    return Listing(
        token=row[0].strip(),
        kind=int(row[2]),
        expiry=expiry_of(row[8]),
        symbol=symbol,
        underlying=row[13].strip(),
        strike=strike_of(row[15]),
        side=row[16].strip(),
        underlying_token=row[17].strip(),
    )


def parse(text: str) -> Master:
    found, skipped = [], 0
    for row in csv.reader(io.StringIO(text)):
        if row and row[0].strip() == "Fytoken":
            continue
        listing = listing_of(row) if row else None
        if listing is None:
            skipped += bool(row)
            continue
        found.append(listing)
    return Master(tuple(found), skipped)


def dated_folders(raw_root: Path) -> list[Path]:
    folder = raw_root / "masters"
    return sorted(p for p in folder.iterdir() if p.is_dir()) if folder.is_dir() else []


def latest_folder(raw_root: Path) -> Path | None:
    dated = dated_folders(raw_root)
    return dated[-1] if dated else None
