import json
import threading
import time
from collections.abc import Callable
from dataclasses import dataclass
from datetime import date
from pathlib import Path

from tools.fyers.answers import RateLimited
from tools.fyers.files import write_json

PER_MINUTE = 400
START_GAP_SECONDS = 0.125
BACKOFF_SECONDS = 65
STOP_AT_BREACHES = 2
DAILY_STOP = 490_000
SECONDS_A_MINUTE = 60


class DayBlocked(Exception):
    pass


@dataclass(frozen=True)
class Breaches:
    path: Path

    def today(self, day: date) -> int:
        try:
            saved = json.loads(self.path.read_text())
        except (FileNotFoundError, json.JSONDecodeError):
            return 0
        if not isinstance(saved, dict) or saved.get("date") != day.isoformat():
            return 0
        count = saved.get("count")
        return count if isinstance(count, int) else STOP_AT_BREACHES

    def add(self, day: date) -> int:
        count = self.today(day) + 1
        write_json(self.path, {"date": day.isoformat(), "count": count})
        return count


@dataclass(frozen=True)
class Daily:
    path: Path

    def today(self, day: date) -> int:
        try:
            saved = json.loads(self.path.read_text())
        except (FileNotFoundError, json.JSONDecodeError):
            return 0
        if not isinstance(saved, dict) or saved.get("date") != day.isoformat():
            return 0
        count = saved.get("count")
        return count if isinstance(count, int) else DAILY_STOP

    def spend(self, day: date) -> int:
        count = self.today(day)
        if count >= DAILY_STOP:
            raise DayBlocked(
                f"{count} requests today; FYERS allows 500000 a day, so the run stops "
                "here. Run download again tomorrow; it resumes."
            )
        write_json(self.path, {"date": day.isoformat(), "count": count + 1})
        return count + 1


def blocked(count: int) -> DayBlocked:
    return DayBlocked(
        f"FYERS answered rate-limit {count} times today; stopped before a third "
        "breach blocks the day. Run download again tomorrow; it resumes."
    )


class Limiter:
    def __init__(
        self,
        breaches: Breaches,
        today: Callable[[], date],
        clock: Callable[[], float] = time.monotonic,
        sleep: Callable[[float], None] = time.sleep,
        per_minute: int = PER_MINUTE,
        daily: Daily | None = None,
    ) -> None:
        self.daily = daily
        self.breaches = breaches
        self.today = today
        self.clock = clock
        self.sleep = sleep
        self.interval = max(SECONDS_A_MINUTE / per_minute, START_GAP_SECONDS)
        self.next_at: float | None = None
        self.paused_until = float("-inf")
        self.lock = threading.Lock()

    def check(self) -> None:
        count = self.breaches.today(self.today())
        if count >= STOP_AT_BREACHES:
            raise blocked(count)

    def run(self, call: Callable[[], dict]) -> dict:
        self.check()
        while True:
            self.wait()
            try:
                return call()
            except RateLimited:
                self.breached()

    def breached(self) -> None:
        with self.lock:
            now = self.clock()
            if now < self.paused_until:
                return
            count = self.breaches.add(self.today())
            if count >= STOP_AT_BREACHES:
                raise blocked(count) from None
            self.paused_until = now + BACKOFF_SECONDS

    def wait(self) -> None:
        with self.lock:
            now = self.clock()
            start = max(now, self.paused_until, self.next_at or now)
            self.next_at = start + self.interval
            if self.daily is not None:
                self.daily.spend(self.today())
        if start > now:
            self.sleep(start - now)
