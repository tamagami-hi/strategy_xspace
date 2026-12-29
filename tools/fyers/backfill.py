import threading
from collections.abc import Callable
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from datetime import date, timedelta
from pathlib import Path

from tools.fyers.answers import contract_lists, expiry_lists
from tools.fyers.client import FyersClient
from tools.fyers.coverage import coverage_record, covered, gap_entry
from tools.fyers.expiryday import FINEST, Series, counted_text, expiry_day_job
from tools.fyers.fetching import Collected, Fetching, Summary, times_of
from tools.fyers.files import read_json, write_json
from tools.fyers.gaps import GapLog
from tools.fyers.greeks import GREEKS, greekless
from tools.fyers.ist import day_end, day_start, in_session, ist_day, windows
from tools.fyers.ladder import STEPS, Cover, Refused, Step, climb
from tools.fyers.listed import contracts_key, fuller, kinds
from tools.fyers.masters import Master
from tools.fyers.rawstore import ErrorLog, Raw, relative
from tools.fyers.reread import parser_pool
from tools.fyers.universe import (
    EXPIRED_FROM,
    REFERENCE,
    active_contracts,
    exchange_of,
    is_symbol,
    stages,
)

CONTRACT_KINDS = frozenset({"future", "option"})
SKIPPED = "skipped"
ONE_DAY = timedelta(days=1)
GAP_STEPS = ("1MIN", "1DAY")
REFERENCE_KIND = "index"
LIST_DAYS = 366


def expiries_key(underlying: str, first: date, last: date) -> str:
    return f"lists/expiries/{underlying}/{first}_{last}"


class Backfill(Fetching):
    gap_steps: tuple[str, ...] = GAP_STEPS

    def __init__(
        self,
        client: FyersClient,
        raw: Raw,
        out: Path,
        masters: dict[str, Master],
        say: Callable[[str], None],
        workers: int = 1,
        parsers: int = 1,
    ) -> None:
        self.client = client
        self.workers = max(1, workers)
        self.parsers = max(1, parsers)
        self.pool: ProcessPoolExecutor | None = None
        self.lock = threading.RLock()
        self.stopping = threading.Event()
        self.raw = raw
        self.masters = masters
        self.say = say
        self.state = out / "_state"
        self.gaps = GapLog(self.state / "gaps.jsonl")
        self.errors = ErrorLog(self.state / "errors.jsonl")
        self.coverage = out / "_coverage"
        self.references: dict[tuple[str, str], frozenset[date]] = {}
        self.summary = Summary()
        self.today = date.min
        self.greekless: frozenset[tuple[str, str]] = frozenset()
        self.failed_before: frozenset[str] = frozenset()

    def guarded(self, work: Callable, item: tuple) -> object:
        if self.stopping.is_set():
            return None
        try:
            return work(*item)
        except BaseException:
            self.stopping.set()
            raise

    def each(self, listed: list[tuple]) -> None:
        jobs = list(dict.fromkeys(listed))
        if self.workers == 1:
            for job in jobs:
                self.instrument(*job)
            return
        pool = ThreadPoolExecutor(self.workers)
        try:
            for future in [
                pool.submit(self.guarded, self.instrument, job) for job in jobs
            ]:
                future.result()
        finally:
            pool.shutdown(wait=True, cancel_futures=True)

    def together(self, work: Callable, items: list[tuple]) -> list:
        pool = ThreadPoolExecutor(self.workers)
        try:
            return list(pool.map(lambda item: self.guarded(work, item), items))
        finally:
            pool.shutdown(wait=True, cancel_futures=True)

    def reference_boundary(self) -> int:
        return day_start(self.today)

    def reference_days(self, exchange: str, step: str) -> frozenset[date]:
        with self.lock:
            return self.reference_held(exchange, step)

    def reference_held(self, exchange: str, step: str) -> frozenset[date]:
        if (exchange, step) not in self.references:
            symbol = REFERENCE.get(exchange)
            times = self.reference_times(symbol, step) if symbol is not None else []
            days = {ist_day(t) for t in times if step != "1MIN" or in_session(t)}
            self.references[(exchange, step)] = frozenset(days)
        return self.references[(exchange, step)]

    def reference_times(self, symbol: str, step: str) -> list[int]:
        steps = STEPS[:1] if step == "1MIN" else STEPS
        boundary = self.reference_boundary()
        collected: Collected = {}
        fetch = self.fetcher(symbol, "history", collected)
        record = read_json(self.cover_path(REFERENCE_KIND, "", symbol))
        held = covered(record, "history", boundary, steps, False)
        covers = climb(steps, boundary, fetch, False, tuple(held or ()))
        named = next(s for s in steps if s.name == step)
        return [
            t
            for cover in covers
            if cover.step == step
            for t in times_of(cover, named, fetch, collected)
        ]

    def cover_path(self, kind: str, place: str, symbol: str) -> Path:
        where = "/".join(part for part in (kind, place, symbol) if part)
        return self.coverage / relative(where, ".json")

    def readable(self, symbol: str, place: str = "") -> bool:
        try:
            ok = is_symbol(symbol) and bool(
                relative(f"{place}/{symbol}".strip("/"), "")
            )
        except ValueError:
            ok = False
        if not ok:
            with self.lock:
                self.errors.record(
                    SKIPPED, None, f"unreadable symbol {symbol[:60]!r}, not asked"
                )
        return ok

    def instrument(
        self,
        symbol: str,
        kind: str,
        endpoint: str,
        boundary: int,
        steps: tuple[Step, ...],
        place: str = "",
    ) -> list[Cover]:
        if not self.readable(symbol, place):
            return []
        path = self.cover_path(kind, place, symbol)
        contract = kind in CONTRACT_KINDS
        record = read_json(path)
        held = tuple(covered(record, endpoint, boundary, steps, contract) or ())
        collected: Collected = {}
        fresh: set[str] = set()
        fetch = self.fetcher(symbol, endpoint, collected, fresh, place)
        covers = climb(steps, boundary, fetch, contract, held)
        if held and tuple(covers) == held:
            self.tally(covered=1)
            return covers
        kept = record.get("gaps", {}) if isinstance(record, dict) else {}
        entries = []
        for at, cover in enumerate(covers):
            if cover.step not in self.gap_steps:
                continue
            if at < len(held) and held[at] == cover:
                entries += [kept[cover.step]] if cover.step in kept else []
                continue
            step = next(s for s in steps if s.name == cover.step)
            times = times_of(cover, step, fetch, collected)
            if times:
                entries.append(self.gap_of(symbol, kind, cover.step, times))
        for entry in entries:
            missing = entry["missing_days"] or entry.get("missing_minutes")
            if entry["step"] in fresh and missing:
                with self.lock:
                    self.gaps.record(entry)
        write_json(path, coverage_record(symbol, kind, endpoint, covers, entries))
        return covers

    def ask_window(
        self, symbol: str, endpoint: str, place: str, start: int, end: int
    ) -> None:
        if not self.readable(symbol, place):
            return
        fetch = self.fetcher(symbol, endpoint, {}, None, place)
        for first, last in windows(ist_day(start), ist_day(end), FINEST.span_days):
            fetch(FINEST, max(start, day_start(first)), day_end(last))

    def ask_expiry_days(self, begin: dict[Series, int]) -> None:
        if begin:
            self.say(f"{counted_text(len(begin))}: that day is asked again")
            jobs = [expiry_day_job(series, start) for series, start in begin.items()]
            self.together(self.ask_window, jobs)

    def gap_of(self, symbol: str, kind: str, step: str, times: list[int]) -> dict:
        exchange = exchange_of(symbol)
        own = REFERENCE.get(exchange) == symbol
        reference = None if own else self.reference_days(exchange, step)
        return gap_entry(symbol, kind, step, times, reference)

    def asked_as(self, underlying: str) -> str:
        return underlying

    def expiry_list(
        self, underlying: str, first: date, last: date
    ) -> frozenset[date] | Refused:
        body, _ = self.asked(
            expiries_key(underlying, first, last),
            lambda: self.client.expiry_dates(self.asked_as(underlying), first, last),
            lambda answer: sum(map(len, expiry_lists(answer))),
        )
        if isinstance(body, Refused):
            return body
        options, futures = expiry_lists(body)
        return frozenset(d for d in (*options, *futures) if d < self.today)

    def expiries(self, underlying: str, floor: date) -> list[date]:
        found: set[date] = set()
        for first, last in windows(floor, self.today - ONE_DAY, LIST_DAYS):
            listed = self.expiry_list(underlying, first, last)
            if not isinstance(listed, Refused):
                found |= listed
        return sorted(found, reverse=True)

    def contract_list(self, underlying: str, expiry: date) -> list[tuple[str, str]]:
        body = self.ask(
            contracts_key(underlying, expiry),
            lambda: self.client.contracts(self.asked_as(underlying), expiry),
            lambda answer: sum(map(len, contract_lists(answer))),
        )
        if body is None:
            return []
        return kinds(fuller(self.raw, underlying, expiry, contract_lists(body)))

    @staticmethod
    def expired_job(
        symbol: str, kind: str, underlying: str, expiry: date, steps: tuple
    ) -> tuple:
        endpoint = GREEKS if kind == "option" else "expired"
        boundary = day_start(expiry + ONE_DAY)
        return (symbol, kind, endpoint, boundary, steps, f"{underlying}/{expiry}")

    def derivatives(self, underlying: str, steps: tuple[Step, ...]) -> list[tuple]:
        self.say(f"{underlying}: contracts")
        if not self.readable(underlying):
            return []
        floor = EXPIRED_FROM.get(exchange_of(underlying))
        listed = [
            self.expired_job(symbol, kind, underlying, expiry, steps)
            for expiry in (self.expiries(underlying, floor) if floor else [])
            for symbol, kind in self.contract_list(underlying, expiry)
        ]
        current = active_contracts(self.masters, underlying, self.today)
        expired = [
            self.expired_job(c.symbol, c.kind, underlying, c.expiry, steps)
            for c in current
            if c.expiry <= self.today
        ] + listed
        live = [
            (
                c.symbol,
                c.kind,
                "history-oi",
                day_start(self.today),
                steps,
                f"{underlying}/{c.expiry}",
            )
            for c in current
            if c.expiry > self.today
        ]
        self.each([job for job in expired if not self.waits(job)] + live)
        return [job for job in expired if self.waits(job)]

    def waits(self, job: tuple) -> bool:
        symbol, kind, *_, place = job
        return kind == "option" and (place, symbol) in self.greekless

    def run(
        self, numbers: tuple[int, ...], steps: tuple[Step, ...], today: date
    ) -> Summary:
        self.today = today
        self.greekless = greekless(self.raw)
        self.failed_before = frozenset(
            e["key"] for e in self.errors.entries() if "key" in e
        )
        self.pool = parser_pool(self.parsers)
        try:
            self.walk_stages(numbers, steps)
        finally:
            if self.pool is not None:
                self.pool.shutdown(cancel_futures=True)
                self.pool = None
        return self.summary

    def walk_stages(self, numbers: tuple[int, ...], steps: tuple[Step, ...]) -> None:
        today = self.today
        for stage in stages(self.masters):
            if stage.number not in numbers:
                continue
            self.say(
                f"Stage {stage.number}: {stage.name}, {', '.join(s.name for s in steps)}"
            )
            self.each(
                [
                    (symbol, stage.spot_kind, "history", day_start(today), steps)
                    for symbol in stage.spots
                ]
            )
            later = []
            for underlying in stage.underlyings:
                later += self.derivatives(underlying, steps)
            if later:
                self.say(
                    f"Stage {stage.number}: {len(later)} contracts asked again for Greeks"
                )
            self.each(later)
