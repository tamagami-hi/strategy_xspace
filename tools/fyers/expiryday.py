import json
from collections.abc import Callable
from datetime import date, datetime, time, timedelta

from tools.fyers.answers import ApiError, candle_times
from tools.fyers.greeks import AGAIN, EXPIRED_ENDPOINTS, GREEKS
from tools.fyers.ist import IST, day_end, day_start
from tools.fyers.kept import Kept, kept_of
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw
from tools.fyers.universe import EXPIRED_FROM, exchange_of

FINEST = STEPS[0]
DAY_OVER = time(16, 0)
ONE_DAY = timedelta(days=1)
ONE_MINUTE = 60
EXPIRED_ANSWERS = EXPIRED_ENDPOINTS | {AGAIN}
Series = tuple[str, date | None, str]


def is_over_its_expiry(item: Kept) -> bool:
    return (
        item.expiry is not None
        and item.endpoint in EXPIRED_ANSWERS
        and item.end >= day_start(item.expiry)
    )


def asked_in_time(raw: Raw, file: str, expiry: date) -> bool:
    try:
        asked = (raw.root / file).stat().st_mtime
    except FileNotFoundError:
        return False
    return asked >= datetime.combine(expiry + ONE_DAY, DAY_OVER, IST).timestamp()


def holds_its_expiry(raw: Raw, item: Kept, entry: dict) -> bool:
    opened = day_start(item.expiry)
    if entry.get("candles", 0) == 0 or item.start >= opened:
        return entry.get("candles", 0) > 0
    try:
        times = candle_times(json.loads(raw.data(entry["file"]) or "{}"))
    except (ApiError, ValueError):
        return False
    return any(stamp >= opened for stamp in times)


def without_expiry_day(
    raw: Raw, first: date, last: date, wanted: Callable[[str], bool]
) -> dict[Series, int]:
    begin: dict[Series, int] = {}
    held: set[Series] = set()
    for entry in raw.entries():
        item = kept_of(entry, FINEST)
        if item is None or not is_over_its_expiry(item):
            continue
        series = (item.underlying, item.expiry, item.symbol)
        if series in held or not first <= item.expiry <= last:
            continue
        if not wanted(item.underlying):
            continue
        in_time = asked_in_time(raw, entry["file"], item.expiry)
        if in_time or holds_its_expiry(raw, item, entry):
            held.add(series)
            begin.pop(series, None)
        else:
            opened = begin.get(series, day_start(item.expiry))
            begin[series] = max(opened, item.start + ONE_MINUTE)
    return dict(sorted(begin.items(), key=lambda kept: (kept[0][1], kept[0])))


def expiry_day_job(series: Series, start: int) -> tuple[str, str, str, int, int]:
    underlying, expiry, symbol = series
    priced = exchange_of(underlying) in EXPIRED_FROM and not symbol.endswith("FUT")
    endpoint = GREEKS if priced else "expired"
    return symbol, endpoint, f"{underlying}/{expiry}", start, day_end(expiry)


def counted_text(count: int) -> str:
    contracts = "1 expired contract" if count == 1 else f"{count} expired contracts"
    return f"{contracts} asked before FYERS had the expiry day"
