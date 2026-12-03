from collections.abc import Callable
from dataclasses import dataclass, replace
from datetime import date
from pathlib import Path

from tools.fyers.answers import ApiError, candle_times, contract_lists, expiry_lists
from tools.fyers.client import FyersClient
from tools.fyers.gaps import GapLog, missing_by_day, runs, weekdays_without
from tools.fyers.ist import ist_day
from tools.fyers.planner import (
    VIX,
    Underlying,
    Window,
    active_future,
    expiry_windows,
    future_symbol,
    future_windows,
    is_symbol,
    option_windows,
    pick_contracts,
    spot_windows,
    vix_windows,
)
from tools.fyers.series import Spot, in_session, spot_from
from tools.fyers.store import Checkpoints, ErrorLog

PROGRESS_EVERY = 100


@dataclass(frozen=True)
class Span:
    underlying: Underlying
    start: date
    end: date


@dataclass(frozen=True)
class Job:
    spans: tuple[Span, ...]
    width: int
    today: date


@dataclass(frozen=True)
class Summary:
    fetched: int = 0
    reused: int = 0
    failed: int = 0


def key_for(kind: str, symbol: str, *parts: date) -> str:
    return "/".join([kind, symbol, *(part.isoformat() for part in parts)])


def gap_entry(
    key: str, body: dict, window: Window, reference: frozenset[date] | None
) -> dict:
    times = candle_times(body)
    traded = {ist_day(t) for t in times if in_session(t)}
    found = missing_by_day(times, traded if reference is None else reference)
    entry = {
        "key": key,
        "from": window[0].isoformat(),
        "to": window[1].isoformat(),
        "candles": len(times),
        "missing_minutes": sum(len(minutes) for minutes in found.values()),
        "missing": {day: runs(minutes) for day, minutes in found.items()},
    }
    if reference is None:
        empty = weekdays_without(traded, *window)
        return {**entry, "days_without_candles": [d.isoformat() for d in empty]}
    return entry


class Download:
    def __init__(
        self,
        client: FyersClient,
        checkpoints: Checkpoints,
        gaps: GapLog,
        errors: ErrorLog,
        say: Callable[[str], None],
    ) -> None:
        self.client = client
        self.checkpoints = checkpoints
        self.gaps = gaps
        self.errors = errors
        self.say = say
        self.summary = Summary()

    def tally(self, **change: int) -> None:
        added = {name: getattr(self.summary, name) + n for name, n in change.items()}
        self.summary = replace(self.summary, **added)
        if change.get("fetched") and self.summary.fetched % PROGRESS_EVERY == 0:
            self.say(f"{self.summary.fetched} requests fetched")

    def ask(
        self, key: str, call: Callable[[], dict], check: Callable[[dict], object]
    ) -> tuple[dict | None, bool]:
        body = self.checkpoints.answer(key)
        if body is not None:
            self.tally(reused=1)
            return body, False
        try:
            body = call()
            check(body)
        except ApiError as error:
            self.errors.record(key, error.code, error.message)
            self.tally(failed=1)
            return None, False
        self.tally(fetched=1)
        return body, True

    def candles(
        self,
        key: str,
        call: Callable[[], dict],
        window: Window,
        reference: frozenset[date] | None,
    ) -> dict | None:
        body, fresh = self.ask(key, call, candle_times)
        if fresh:
            entry = gap_entry(key, body, window, reference)
            if entry["missing_minutes"] or entry.get("days_without_candles"):
                self.gaps.record(entry)
            self.checkpoints.keep(key, body)
        return body

    def listing(
        self, key: str, call: Callable[[], dict], check: Callable[[dict], object]
    ) -> dict | None:
        body, fresh = self.ask(key, call, check)
        if fresh:
            self.checkpoints.keep(key, body)
        return body

    def run(self, job: Job) -> Summary:
        spots = [self.spot(span) for span in job.spans]
        start = min(span.start for span in job.spans)
        end = max(span.end for span in job.spans)
        self.vix(start, end, spots[0])
        for span, spot in zip(job.spans, spots, strict=True):
            self.derivatives(span, job, spot)
        return self.summary

    def spot(self, span: Span) -> Spot:
        underlying = span.underlying
        self.say(f"{underlying.name}: the spot")
        bodies = [
            self.candles(
                key_for("spot", underlying.spot, *window),
                lambda w=window: self.client.history(underlying.spot, *w, oi=False),
                window,
                None,
            )
            for window in spot_windows(span.start, span.end)
        ]
        return spot_from([body for body in bodies if body is not None])

    def vix(self, start: date, end: date, reference: Spot) -> None:
        self.say("India VIX")
        for window in vix_windows(start, end):
            body = self.candles(
                key_for("vix", VIX, *window),
                lambda w=window: self.client.history(VIX, *w, oi=False),
                window,
                reference.days_within(*window),
            )
            if body is None:
                self.say("India VIX: FYERS refused it; see errors.jsonl")
                return

    def derivatives(self, span: Span, job: Job, spot: Spot) -> None:
        underlying = span.underlying
        self.say(f"{underlying.name}: expiries")
        options: set[date] = set()
        futures: set[date] = set()
        for window in expiry_windows(span.start, span.end):
            body = self.listing(
                key_for("expiries", underlying.spot, *window),
                lambda w=window: self.client.expiry_dates(underlying.spot, *w),
                expiry_lists,
            )
            found = expiry_lists(body) if body is not None else ([], [])
            options |= set(found[0])
            futures |= set(found[1])
        expired = [d for d in sorted(options) if d < job.today]
        self.options(span, job.width, spot, expired)
        self.futures(span, spot, [d for d in sorted(futures) if d < job.today])

    def contracts(
        self, underlying: Underlying, expiry: date
    ) -> tuple[list[str], list[str]]:
        body = self.listing(
            key_for("contracts", underlying.spot, expiry),
            lambda: self.client.contracts(underlying.spot, expiry),
            contract_lists,
        )
        return contract_lists(body) if body is not None else ([], [])

    def options(self, span: Span, width: int, spot: Spot, expiries: list[date]) -> None:
        underlying = span.underlying
        self.say(f"{underlying.name}: options")
        for expiry, window in option_windows(expiries, span.start, span.end):
            reference = spot.close_before(window[0])
            if reference is None:
                self.gaps.record(
                    {
                        "kind": "options",
                        "underlying": underlying.name,
                        "expiry": expiry.isoformat(),
                        "unplanned": f"no spot close before {window[0].isoformat()}",
                    }
                )
                continue
            listed, _ = self.contracts(underlying, expiry)
            for symbol in pick_contracts(listed, underlying, expiry, reference, width):
                self.candles(
                    key_for("expired", symbol, *window),
                    lambda s=symbol, w=window: self.client.expired_history(s, *w),
                    window,
                    spot.days_within(*window),
                )

    def futures(self, span: Span, spot: Spot, expiries: list[date]) -> None:
        underlying = span.underlying
        self.say(f"{underlying.name}: the near-month future")
        for expiry, window in future_windows(expiries, span.start, span.end):
            _, listed = self.contracts(underlying, expiry)
            wanted = future_symbol(underlying, expiry)
            if wanted not in listed or not is_symbol(wanted):
                key = key_for("expired", wanted, *window)
                self.errors.record(
                    key, None, f"{wanted} is not among the expiry's contracts"
                )
                continue
            self.candles(
                key_for("expired", wanted, *window),
                lambda s=wanted, w=window: self.client.expired_history(s, *w),
                window,
                spot.days_within(*window),
            )
        active = active_future(underlying, expiries, span.start, span.end)
        if active is not None:
            symbol, window = active
            self.candles(
                key_for("history", symbol, *window),
                lambda: self.client.history(symbol, *window, oi=True),
                window,
                spot.days_within(*window),
            )


def open_download(
    out: Path, client: FyersClient, say: Callable[[str], None]
) -> Download:
    out.mkdir(parents=True, exist_ok=True)
    return Download(
        client,
        Checkpoints(out),
        GapLog(out / "gaps.jsonl"),
        ErrorLog(out / "errors.jsonl"),
        say,
    )
