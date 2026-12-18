import threading
from collections.abc import Callable
from dataclasses import dataclass
from datetime import date, timedelta
from pathlib import Path

from tools.fyers.answers import ApiError, Refusal, contract_lists, expiry_lists
from tools.fyers.backfill import Backfill
from tools.fyers.chain import listings
from tools.fyers.client import RETRIES, Answer, FyersClient
from tools.fyers.fetching import candles_in, key_of
from tools.fyers.files import append_line
from tools.fyers.greeks import GREEKS, REFUSED
from tools.fyers.ist import day_end, day_start
from tools.fyers.masters import Master
from tools.fyers.rawstore import ErrorLog, Raw
from tools.fyers.seconds_plan import (
    LIVE,
    ONE_DAY,
    RESOLUTION,
    SECONDS,
    Ask,
    Chain,
    by_expiry,
    expiries_key,
    list_span,
    nearest,
    spot_key,
)
from tools.fyers.universe import FIRST_UNDERLYINGS, active_contracts

EMPTY_STOP = 7
REFUSED_STOP = 3
DAYS_BACK = 75
WEEKEND = 5


@dataclass(frozen=True)
class Walk:
    days: tuple[date, ...]
    outright: bool


def walk_line(
    spot: str, how: str, day: date, days: tuple, quiet: list, error: ApiError | None
) -> str:
    said = f" (code {error.code}: {error.message})" if error is not None else ""
    if how == "outright":
        return (
            f"{spot}: FYERS refused 5-second candles for {REFUSED_STOP} days to {day} "
            f"before any day with candles{said}. Prime may have ended; nothing more "
            f"is asked for {spot}."
        )
    found = (
        f"{len(days)} trading days from {days[0]} to {days[-1]}"
        if days
        else "no trading day"
    )
    newer = [d for d in quiet if days and d > days[0]]
    if newer:
        found += "; weekdays without candles: " + ", ".join(map(str, sorted(newer)))
    ends = {
        "refused": f"FYERS refused {day}{said}, the edge of its 5-second window",
        "no candles": f"no candles for {EMPTY_STOP} days to {day}, so the walk ends",
        "limit": f"the walk stopped at its limit of {DAYS_BACK} days, {day}, unrefused",
    }
    return f"{spot}: {found}; {ends[how]}"


class Seconds(Backfill):
    def __init__(
        self,
        client: FyersClient,
        raw: Raw,
        out: Path,
        masters: dict[str, Master],
        say: Callable[[str], None],
        workers: int = 1,
    ) -> None:
        super().__init__(client, raw, out, masters, say, workers=workers)
        self.state = out / "_state" / SECONDS
        self.errors = ErrorLog(self.state / "errors.jsonl")
        self.no_greeks = threading.Event()

    def spot_day(self, spot: str, day: date) -> int | Refusal | None:
        key = spot_key(spot, day)
        kept = self.raw.done.get(key)
        if kept is not None:
            self.tally(reused=1)
            return int(kept.get("candles") or 0)
        start, end = day_start(day), day_end(day)
        retries = 0 if key in self.failed_before else RETRIES
        try:
            body, _ = self.answer_of(
                key,
                lambda: self.client.history(
                    spot, RESOLUTION, start, end, False, retries
                ),
                candles_in,
            )
        except Refusal as error:
            with self.lock:
                self.errors.record(key, error.code, error.message)
            return error
        except ApiError as error:
            self.failed_on(key, error)
            return None
        return candles_in(body)

    def walk(self, spot: str) -> Walk:
        found: list[date] = []
        quiet: list[date] = []
        empty = refused = 0
        day = self.today - ONE_DAY
        while day >= self.today - timedelta(days=DAYS_BACK):
            got = self.spot_day(spot, day)
            if isinstance(got, Refusal):
                refused += 1
                if found:
                    return self.ended(spot, "refused", day, found, quiet, got)
                if refused >= REFUSED_STOP:
                    return self.ended(spot, "outright", day, found, quiet, got)
            elif got is not None:
                empty = 0 if got else empty + 1
                if got:
                    found.append(day)
                elif day.weekday() < WEEKEND:
                    quiet.append(day)
                if empty >= EMPTY_STOP:
                    return self.ended(spot, "no candles", day, found, quiet)
            day -= ONE_DAY
        return self.ended(spot, "limit", day + ONE_DAY, found, quiet)

    def ended(
        self,
        spot: str,
        how: str,
        day: date,
        found: list[date],
        quiet: list[date],
        error: ApiError | None = None,
    ) -> Walk:
        days = tuple(sorted(found))
        entry = {
            "on": self.today.isoformat(),
            "spot": spot,
            "how": how,
            "day": day.isoformat(),
            "oldest": days[0].isoformat() if days else None,
            "trading_days": len(days),
        }
        if error is not None:
            entry = {**entry, "code": error.code, "message": error.message}
        append_line(self.state / "edges.jsonl", entry)
        self.say(walk_line(spot, how, day, days, quiet, error))
        return Walk(days, how == "outright")

    def expired_expiries(
        self, underlying: str, first_day: date
    ) -> tuple[set[date], set[date]] | None:
        first, last = list_span(first_day, self.today)
        body = self.ask(
            expiries_key(underlying, first, last),
            lambda: self.client.expiry_dates(underlying, first, last),
            lambda answer: sum(map(len, expiry_lists(answer))),
        )
        if body is None:
            return None
        options, futures = expiry_lists(body)
        return (
            {d for d in options if d < self.today},
            {d for d in futures if d < self.today},
        )

    def listed(self, underlying: str, expiry: date) -> tuple[list, list] | None:
        body = self.ask(
            key_of(SECONDS, "lists", "contracts", underlying, str(expiry)),
            lambda: self.client.contracts(underlying, expiry),
            lambda answer: sum(map(len, contract_lists(answer))),
        )
        return None if body is None else contract_lists(body)

    def chain(self, underlying: str, days: tuple[date, ...]) -> Chain | None:
        expired = self.expired_expiries(underlying, days[0])
        if expired is None:
            self.say(
                f"{underlying}: FYERS' expiry list was not had, so its futures and "
                "options wait for the next run"
            )
            return None
        expired_options, expired_futures = expired
        live = active_contracts(self.masters, underlying, self.today)
        options, futures = by_expiry(live, "option"), by_expiry(live, "future")
        option_expiries = frozenset(options) | expired_options
        wanted = {nearest(option_expiries, d) for d in days} - {None}
        wanted_futures = {e for e in expired_futures if e >= days[0]}
        lists = {
            e: self.listed(underlying, e)
            for e in sorted({e for e in wanted if e < self.today} | wanted_futures)
        }
        missing = [str(e) for e, got in lists.items() if got is None]
        if missing:
            self.say(
                f"{underlying}: no contract list for {', '.join(missing)}; "
                "those days' contracts wait for the next run"
            )
        had = {e: got for e, got in lists.items() if got is not None}
        return Chain(
            underlying,
            self.today,
            option_expiries,
            {
                **options,
                **{e: tuple(sorted(g[0])) for e, g in had.items() if e in wanted},
            },
            {
                **futures,
                **{
                    e: tuple(sorted(g[1]))
                    for e, g in had.items()
                    if e in wanted_futures
                },
            },
            listings(set(futures) | expired_futures),
        )

    def kept(self, ask: Ask) -> bool:
        if ask.plain and ask.plain in self.raw.done:
            return True
        return ask.key in self.raw.done and self.raw.status(ask.key) != REFUSED

    def asks_of(self, underlying: str, days: tuple[date, ...]) -> list[Ask]:
        chain = self.chain(underlying, days)
        if chain is None:
            return []
        every = [ask for day in days for ask in chain.asks(day)]
        fresh = [ask for ask in every if not self.kept(ask)]
        self.tally(reused=len(every) - len(fresh))
        self.say(
            f"{underlying}: {len(fresh)} requests for {len(days)} days, "
            f"{len(every) - len(fresh)} kept from earlier runs"
        )
        return fresh

    def instrument(
        self, key: str, plain: str, symbol: str, endpoint: str, start: int, end: int
    ) -> list:
        retries = 0 if key in self.failed_before else RETRIES

        def expired(greeks: bool) -> Answer:
            return self.client.expired_history(
                symbol, RESOLUTION, start, end, greeks, retries
            )

        if endpoint == LIVE:
            self.asked(
                key,
                lambda: self.client.history(
                    symbol, RESOLUTION, start, end, True, retries
                ),
                candles_in,
            )
        elif endpoint == GREEKS and not self.no_greeks.is_set():
            self.with_greeks(key, plain, expired)
            self.greeks_seen(key, symbol)
        else:
            self.asked(plain or key, lambda: expired(False), candles_in)
        return []

    def greeks_seen(self, key: str, symbol: str) -> None:
        if self.raw.status(key) != REFUSED:
            return
        with self.lock:
            if self.no_greeks.is_set():
                return
            self.no_greeks.set()
        self.say(
            f"Greeks at 5 seconds refused for {symbol} (in _state/{SECONDS}/errors.jsonl);"
            " this run asks the other expired options without them"
        )

    def run_seconds(self, today: date) -> bool:
        self.today = today
        self.failed_before = frozenset(
            e["key"] for e in self.errors.entries() if "key" in e
        )
        walks = {spot: self.walk(spot) for spot in FIRST_UNDERLYINGS}
        if all(walk.outright for walk in walks.values()):
            self.say(
                "FYERS refused 5-second candles for every spot: Prime may have ended. "
                "Nothing more is asked; the command ends with exit 0."
            )
            return False
        asks = [
            ask
            for spot, walk in walks.items()
            if walk.days
            for ask in self.asks_of(spot, walk.days)
        ]
        ordered = sorted(asks, key=lambda ask: ask.start)
        self.each(
            [(a.key, a.plain, a.symbol, a.endpoint, a.start, a.end) for a in ordered]
        )
        return True
