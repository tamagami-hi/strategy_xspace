import json
import threading
from collections.abc import Callable
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass, replace

from tools.fyers.answers import ApiError, Refusal, candle_times
from tools.fyers.client import RETRIES, Answer, FyersClient
from tools.fyers.greeks import EXPIRED_ENDPOINTS, GREEKS, REFUSED
from tools.fyers.ladder import Cover, Fetch, Refused, Step
from tools.fyers.rawstore import ErrorLog, Raw
from tools.fyers.reread import reread

PROGRESS_EVERY = 100
Collected = dict[tuple[str, int, int], list[int]]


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


class Fetching:
    client: FyersClient
    raw: Raw
    errors: ErrorLog
    lock: threading.RLock
    pool: ProcessPoolExecutor | None
    failed_before: frozenset[str]
    say: Callable[[str], None]
    summary: Summary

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
    ) -> tuple[dict | Refused, bool]:
        try:
            return self.answer_of(key, call, count)
        except ApiError as error:
            self.failed_on(key, error)
            return Refused(error.code), False

    def failed_on(self, key: str, error: ApiError) -> None:
        with self.lock:
            self.errors.record(key, error.code, error.message)
        self.tally(failed=1)

    def with_greeks(
        self, key: str, plain: str, call: Callable[[bool], Answer]
    ) -> tuple[dict | Refused, bool]:
        if self.raw.status(key) != REFUSED:
            try:
                return self.answer_of(key, lambda: call(True), candles_in)
            except Refusal as error:
                self.refused(key, error)
            except ApiError as error:
                self.failed_on(key, error)
                return Refused(error.code), False
        return self.asked(plain, lambda: call(False), candles_in)

    def refused(self, key: str, error: ApiError) -> None:
        marker = {"s": REFUSED, "code": error.code, "message": error.message}
        with self.lock:
            self.errors.record(key, error.code, error.message)
            self.raw.keep(key, json.dumps(marker), REFUSED, 0)

    def reused(self, key: str) -> list[int] | None:
        times = reread(self.pool, self.raw, key, self.say)
        if times is not None:
            self.tally(reused=1)
        return times

    def ask(
        self, key: str, call: Callable[[], Answer], count: Callable[[dict], int]
    ) -> dict | None:
        body = self.asked(key, call, count)[0]
        return None if isinstance(body, Refused) else body

    def fetcher(
        self,
        symbol: str,
        endpoint: str,
        collected: Collected,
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

        def fetch(step: Step, start: int, end: int) -> list[int] | Refused:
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
                if isinstance(body, Refused):
                    return body
                times = candle_times(body)
            collected[(step.name, start, end)] = times
            return times

        return fetch


def times_of(cover: Cover, step: Step, fetch: Fetch, collected: Collected) -> list[int]:
    for window in cover.windows:
        if (step.name, window.start, window.end) not in collected:
            fetch(step, window.start, window.end)
    return [
        t
        for window in cover.windows
        for t in collected.get((step.name, window.start, window.end), [])
    ]
