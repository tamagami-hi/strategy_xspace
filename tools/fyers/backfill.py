import json
import threading
from collections.abc import Callable
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from dataclasses import dataclass, replace
from datetime import date, timedelta
from pathlib import Path

from tools.fyers.answers import (
    ApiError,
    Refusal,
    candle_times,
    contract_lists,
    expiry_lists,
)
from tools.fyers.client import RETRIES, Answer, FyersClient
from tools.fyers.coverage import coverage_record, covered, gap_entry
from tools.fyers.files import read_json, write_json
from tools.fyers.gaps import GapLog
from tools.fyers.greeks import EXPIRED_ENDPOINTS, GREEKS, REFUSED, greekless
from tools.fyers.ist import day_start, in_session, ist_day, windows
from tools.fyers.ladder import STEPS, Cover, Fetch, Step, climb
from tools.fyers.masters import Master
from tools.fyers.rawstore import ErrorLog, Raw, relative
from tools.fyers.reread import parser_pool, times_in
from tools.fyers.universe import (
    EXPIRED_FROM,
    REFERENCE,
    active_contracts,
    exchange_of,
    is_symbol,
    stages,
)

PROGRESS_EVERY = 100
CONTRACT_KINDS = frozenset({"future", "option"})
SKIPPED = "skipped"
ONE_DAY = timedelta(days=1)
GAP_STEPS = ("1MIN", "1DAY")


def key_of(*parts: str) -> str:
    return "/".join(part for part in parts if part)


def candles_in(body: dict) -> int:
    return len(candle_times(body))


@dataclass(frozen=True)
class Summary:
    fetched: int = 0
    reused: int = 0
    failed: int = 0
    covered: int = 0


class Backfill:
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
        self.gaps = GapLog(out / "_state" / "gaps.jsonl")
        self.errors = ErrorLog(out / "_state" / "errors.jsonl")
        self.coverage = out / "_coverage"
        self.references: dict[tuple[str, str], frozenset[date]] = {}
        self.summary = Summary()
        self.today = date.min
        self.greekless: frozenset[tuple[str, str]] = frozenset()
        self.failed_before: frozenset[str] = frozenset()

    def tally(self, **change: int) -> None:
        with self.lock:
            added = {n: getattr(self.summary, n) + k for n, k in change.items()}
            self.summary = replace(self.summary, **added)
            if change.get("fetched") and self.summary.fetched % PROGRESS_EVERY == 0:
                self.say(f"{self.summary.fetched} requests fetched")

    def answer_of(
        self, key: str, call: Callable[[], Answer], count: Callable[[dict], int]
    ) -> tuple[dict, bool]:
        text = self.raw.text(key)
        if text is not None:
            self.tally(reused=1)
            return json.loads(text), False
        got = call()
        counted = count(got.body)
        with self.lock:
            self.raw.keep(key, got.text, got.body.get("s"), counted)
        self.tally(fetched=1)
        return got.body, True

    def asked(
        self, key: str, call: Callable[[], Answer], count: Callable[[dict], int]
    ) -> tuple[dict | None, bool]:
        try:
            return self.answer_of(key, call, count)
        except ApiError as error:
            self.failed_on(key, error)
            return None, False

    def failed_on(self, key: str, error: ApiError) -> None:
        with self.lock:
            self.errors.record(key, error.code, error.message)
        self.tally(failed=1)

    def with_greeks(
        self, key: str, plain: str, call: Callable[[bool], Answer]
    ) -> tuple[dict | None, bool]:
        if self.raw.status(key) != REFUSED:
            try:
                return self.answer_of(key, lambda: call(True), candles_in)
            except Refusal as error:
                self.refused(key, error)
            except ApiError as error:
                self.failed_on(key, error)
                return None, False
        return self.asked(plain, lambda: call(False), candles_in)

    def refused(self, key: str, error: ApiError) -> None:
        marker = {"s": REFUSED, "code": error.code, "message": error.message}
        with self.lock:
            self.errors.record(key, error.code, error.message)
            self.raw.keep(key, json.dumps(marker), REFUSED, 0)

    def reused(self, key: str) -> list[int] | None:
        entry = self.raw.done.get(key) if self.pool is not None else None
        if entry is None or entry.get("s") == REFUSED:
            return None
        try:
            data = (self.raw.root / entry["file"]).read_bytes()
        except FileNotFoundError:
            return None
        times = self.pool.submit(times_in, data, self.raw.codec.suffix).result()
        self.tally(reused=1)
        return times

    def ask(
        self, key: str, call: Callable[[], Answer], count: Callable[[dict], int]
    ) -> dict | None:
        return self.asked(key, call, count)[0]

    def guarded(self, job: tuple) -> None:
        if self.stopping.is_set():
            return
        try:
            self.instrument(*job)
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
            for future in [pool.submit(self.guarded, job) for job in jobs]:
                future.result()
        finally:
            pool.shutdown(wait=True, cancel_futures=True)

    def fetcher(
        self,
        symbol: str,
        endpoint: str,
        collected: dict[str, list[int]],
        fresh: set[str] | None = None,
        place: str = "",
    ) -> Fetch:
        def call(
            step: Step, start: int, end: int, retries: int, greeks: bool = False
        ) -> Answer:
            if endpoint in EXPIRED_ENDPOINTS:
                return self.client.expired_history(
                    symbol, step.resolution, start, end, greeks, retries
                )
            return self.client.history(
                symbol, step.resolution, start, end, endpoint == "history-oi", retries
            )

        def fetch(step: Step, start: int, end: int) -> list[int] | None:
            window = f"{start}-{end}"
            key = key_of(step.name, endpoint, place, symbol, window)
            retries = 0 if key in self.failed_before else RETRIES
            if endpoint == GREEKS:
                plain = key_of(step.name, "expired", place, symbol, window)
                times = self.reused(key if self.raw.status(key) != REFUSED else plain)
                if times is None:
                    body, fetched = self.with_greeks(
                        key,
                        plain,
                        lambda greeks: call(step, start, end, retries, greeks),
                    )
            else:
                times = self.reused(key)
                if times is None:
                    body, fetched = self.asked(
                        key, lambda: call(step, start, end, retries), candles_in
                    )
            if times is None:
                if fresh is not None and fetched:
                    fresh.add(step.name)
                if body is None:
                    return None
                times = candle_times(body)
            collected.setdefault(step.name, []).extend(times)
            return times

        return fetch

    def reference_days(self, exchange: str, step: str) -> frozenset[date]:
        with self.lock:
            return self.reference_held(exchange, step)

    def reference_held(self, exchange: str, step: str) -> frozenset[date]:
        if (exchange, step) not in self.references:
            symbol = REFERENCE.get(exchange)
            collected: dict[str, list[int]] = {}
            if symbol is not None:
                steps = STEPS[:1] if step == "1MIN" else STEPS
                climb(
                    steps,
                    day_start(self.today),
                    self.fetcher(symbol, "history", collected),
                    False,
                )
            times = collected.get(step, [])
            days = {ist_day(t) for t in times if step != "1MIN" or in_session(t)}
            self.references[(exchange, step)] = frozenset(days)
        return self.references[(exchange, step)]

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
        where = "/".join(part for part in (kind, place, symbol) if part)
        path = self.coverage / relative(where, ".json")
        contract = kind in CONTRACT_KINDS
        held = covered(read_json(path), endpoint, boundary, steps, contract)
        if held is not None:
            self.tally(covered=1)
            return held
        collected: dict[str, list[int]] = {}
        fresh: set[str] = set()
        fetch = self.fetcher(symbol, endpoint, collected, fresh, place)
        covers = climb(steps, boundary, fetch, contract=contract)
        exchange = exchange_of(symbol)
        own = REFERENCE.get(exchange) == symbol
        entries = [
            gap_entry(
                symbol,
                kind,
                step,
                collected[step],
                None if own else self.reference_days(exchange, step),
            )
            for step in GAP_STEPS
            if collected.get(step)
        ]
        for entry in entries:
            missing = entry["missing_days"] or entry.get("missing_minutes")
            if entry["step"] in fresh and missing:
                with self.lock:
                    self.gaps.record(entry)
        write_json(path, coverage_record(symbol, kind, endpoint, covers, entries))
        return covers

    def expiries(self, underlying: str, floor: date) -> list[date]:
        found: set[date] = set()
        for first, last in windows(floor, self.today - ONE_DAY, 366):
            body = self.ask(
                f"lists/expiries/{underlying}/{first}_{last}",
                lambda a=first, b=last: self.client.expiry_dates(underlying, a, b),
                lambda answer: sum(map(len, expiry_lists(answer))),
            )
            if body is not None:
                options, futures = expiry_lists(body)
                found |= set(options) | set(futures)
        return sorted((d for d in found if d < self.today), reverse=True)

    def contract_list(self, underlying: str, expiry: date) -> list[tuple[str, str]]:
        body = self.ask(
            f"lists/contracts/{underlying}/{expiry}",
            lambda: self.client.contracts(underlying, expiry),
            lambda answer: sum(map(len, contract_lists(answer))),
        )
        if body is None:
            return []
        options, futures = contract_lists(body)
        return [(s, "future") for s in futures] + [(s, "option") for s in options]

    def derivatives(self, underlying: str, steps: tuple[Step, ...]) -> list[tuple]:
        self.say(f"{underlying}: contracts")
        if not self.readable(underlying):
            return []
        floor = EXPIRED_FROM.get(exchange_of(underlying))
        later: list[tuple] = []
        jobs: list[tuple] = []
        for expiry in self.expiries(underlying, floor) if floor else []:
            boundary = day_start(expiry + ONE_DAY)
            place = f"{underlying}/{expiry}"
            for symbol, kind in self.contract_list(underlying, expiry):
                endpoint = GREEKS if kind == "option" else "expired"
                job = (symbol, kind, endpoint, boundary, steps, place)
                waits = kind == "option" and (place, symbol) in self.greekless
                (later if waits else jobs).append(job)
        active = [
            (
                contract.symbol,
                contract.kind,
                "history-oi",
                day_start(self.today),
                steps,
                f"{underlying}/{contract.expiry}",
            )
            for contract in active_contracts(self.masters, underlying, self.today)
        ]
        self.each(jobs + active)
        return later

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
