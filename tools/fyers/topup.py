from collections.abc import Callable
from dataclasses import dataclass
from datetime import date, datetime

from tools.fyers.backfill import Backfill
from tools.fyers.expiryday import (
    DAY_OVER,
    ONE_DAY,
    Series,
    without_expiry_day,
)
from tools.fyers.fetching import Summary, key_of
from tools.fyers.greeks import GREEKS
from tools.fyers.ist import IST, day_end, day_start
from tools.fyers.kept import Kept, kept_items
from tools.fyers.ladder import STEPS, Cover, window_start
from tools.fyers.masters import Master
from tools.fyers.rawstore import Raw
from tools.fyers.universe import EXPIRED_FROM, active_contracts, exchange_of, stages

MINUTE = STEPS[0]


@dataclass(frozen=True)
class Span:
    first: date
    last: date
    today: date


def last_day(now: datetime) -> date:
    local = now.astimezone(IST)
    return local.date() if local.time() >= DAY_OVER else local.date() - ONE_DAY


def through(span: Span) -> date:
    return min(span.last, span.today - ONE_DAY)


def listed_in(masters: dict[str, Master], numbers: tuple[int, ...]) -> frozenset[str]:
    return frozenset(
        underlying
        for stage in stages(masters)
        if stage.number in numbers
        for underlying in stage.underlyings
    )


def without_expiry_in(
    raw: Raw, span: Span, wanted: Callable[[str], bool]
) -> dict[Series, int]:
    return without_expiry_day(raw, span.first - ONE_DAY, through(span), wanted)


def held_until(raw: Raw, wanted: Callable[[Kept], bool]) -> dict[Series, int]:
    ends: dict[Series, int] = {}
    for item in filter(wanted, kept_items(raw, MINUTE)):
        series = (item.underlying, item.expiry, item.symbol)
        ends[series] = max(ends.get(series, 0), item.end)
    return ends


def reaches(first: date) -> Callable[[Kept], bool]:
    start = day_start(first)
    return lambda k: k.expiry is None or k.expiry >= first or k.end >= start


def missing(held: dict[Series, int], series: Series, span: Span, last: date) -> tuple:
    start = max(day_start(span.first), held.get(series, 0) + 1)
    end = day_end(last)
    return (start, end) if start <= end else ()


def whole_window(underlying: str, expiry: date) -> tuple[int, int]:
    end = day_end(expiry)
    return window_start(MINUTE, end, EXPIRED_FROM[exchange_of(underlying)]), end


def missing_whole(raw: Raw, series: Series) -> tuple:
    underlying, expiry, symbol = series
    start, end = whole_window(underlying, expiry)
    place = f"{underlying}/{expiry}"
    key = key_of(MINUTE.name, "expired", place, symbol, f"{start}-{end}")
    return () if key in raw.done else (start, end)


def missing_expired(
    raw: Raw, held: dict[Series, int], series: Series, span: Span
) -> tuple:
    if series[2].endswith("FUT"):
        return missing_whole(raw, series)
    return missing(held, series, span, series[1])


def expired_and_held(
    raw: Raw, held: dict[Series, int], span: Span, listed: frozenset[str]
) -> dict[str, dict[Series, tuple]]:
    found: dict[str, dict[Series, tuple]] = {}
    for series in held:
        underlying, expiry, _ = series
        if underlying in listed and span.first <= expiry <= through(span):
            window = missing_expired(raw, held, series, span)
            if window:
                found.setdefault(underlying, {})[series] = window
    return found


def endpoint_of(symbol: str) -> str:
    return "expired" if symbol.endswith("FUT") else GREEKS


def spot_jobs(spots: tuple[str, ...], held: dict[Series, int], span: Span) -> list:
    found = [(s, missing(held, ("", None, s), span, span.last)) for s in spots]
    return [(s, "history", "", *window) for s, window in found if window]


def live_jobs(
    masters: dict[str, Master], underlying: str, held: dict[Series, int], span: Span
) -> list:
    jobs = []
    for c in active_contracts(masters, underlying, span.last + ONE_DAY):
        window = missing(held, (underlying, c.expiry, c.symbol), span, span.last)
        if window:
            jobs.append((c.symbol, "history-oi", f"{underlying}/{c.expiry}", *window))
    return jobs


def expected(
    masters: dict[str, Master], raw: Raw, numbers: tuple[int, ...], span: Span
) -> dict[int, int]:
    held = held_until(raw, reaches(span.first))
    listed = listed_in(masters, numbers)
    again = without_expiry_in(raw, span, listed.__contains__)
    expired = expired_and_held(raw, held, span, listed)
    counts = {}
    for stage in stages(masters):
        if stage.number not in numbers:
            continue
        jobs = spot_jobs(stage.spots, held, span)
        for underlying in stage.underlyings:
            jobs += live_jobs(masters, underlying, held, span)
        since = [s for name in stage.underlyings for s in expired.get(name, ())]
        late = [series for series in again if series[0] in stage.underlyings]
        counts[stage.number] = len(jobs) + len(since) + len(late)
    return counts


def expected_text(
    masters: dict[str, Master], raw: Raw, numbers: tuple[int, ...], span: Span
) -> str:
    counts = expected(masters, raw, numbers, span)
    lines = [f"Stage {number}: ~{count} requests" for number, count in counts.items()]
    total = (
        f"Top-up of 1MIN from {span.first} to {span.last}: "
        f"~{sum(counts.values())} requests. Nothing was called."
    )
    return "\n".join([*lines, total])


class TopUp(Backfill):
    def instrument(
        self, symbol: str, endpoint: str, place: str, start: int, end: int
    ) -> list[Cover]:
        self.ask_window(symbol, endpoint, place, start, end)
        return []

    def expired_since(
        self,
        underlying: str,
        held: dict[Series, int],
        span: Span,
        by_name: dict[Series, tuple],
    ) -> list:
        if exchange_of(underlying) not in EXPIRED_FROM:
            return []
        listed = {
            (underlying, expiry, symbol): ()
            for expiry in self.expiries(underlying, span.first)
            if expiry <= span.last
            for symbol, _ in self.contract_list(underlying, expiry)
        }
        for series in listed:
            listed[series] = missing_expired(self.raw, held, series, span)
        unlisted = len(by_name.keys() - listed.keys())
        if unlisted:
            self.say(
                f"{underlying}: FYERS' lists lack {unlisted} expired contracts held "
                "while they were live; they are asked by name"
            )
        return [
            (symbol, endpoint_of(symbol), f"{underlying}/{expiry}", *window)
            for (_, expiry, symbol), window in {**by_name, **listed}.items()
            if window
        ]

    def run_topup(
        self, numbers: tuple[int, ...], masters: dict[str, Master], span: Span
    ) -> Summary:
        self.masters = masters
        self.today = span.today
        self.failed_before = frozenset(
            e["key"] for e in self.errors.entries() if "key" in e
        )
        held = held_until(self.raw, reaches(span.first))
        listed = listed_in(masters, numbers)
        again = without_expiry_in(self.raw, span, listed.__contains__)
        expired = expired_and_held(self.raw, held, span, listed)
        for stage in stages(masters):
            if stage.number not in numbers:
                continue
            self.say(f"Stage {stage.number}: {stage.name}, {span.first} to {span.last}")
            self.ask_expiry_days(
                {s: at for s, at in again.items() if s[0] in stage.underlyings}
            )
            self.each(spot_jobs(stage.spots, held, span))
            for underlying in stage.underlyings:
                if not self.readable(underlying):
                    continue
                by_name = expired.get(underlying, {})
                jobs = self.expired_since(underlying, held, span, by_name)
                jobs += live_jobs(masters, underlying, held, span)
                self.say(f"{underlying}: {len(jobs)} contracts")
                self.each(jobs)
        return self.summary
