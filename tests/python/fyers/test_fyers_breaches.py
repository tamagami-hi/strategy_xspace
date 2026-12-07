import threading
from datetime import date

import pytest
from tools.fyers.answers import RateLimited
from tools.fyers.limiter import (
    BACKOFF_SECONDS,
    STOP_AT_BREACHES,
    Breaches,
    DayBlocked,
    Limiter,
)

DAY = date(2026, 12, 3)
WORKERS = 8


class Clock:
    def __init__(self, moving):
        self.now = 1000.0
        self.moving = moving
        self.slept = []

    def clock(self):
        return self.now

    def sleep(self, seconds):
        self.slept.append(seconds)
        if self.moving:
            self.now += seconds


def limiter(tmp_path, clock):
    return Limiter(
        Breaches(tmp_path / "limits.json"), lambda: DAY, clock.clock, clock.sleep
    )


def count(tmp_path):
    return Breaches(tmp_path / "limits.json").today(DAY)


def outcome(action):
    try:
        action()
    except DayBlocked as error:
        return error
    return None


def burst(pace):
    together = threading.Barrier(WORKERS, timeout=10)
    results = []
    guard = threading.Lock()

    def worker():
        answers = iter(["limited", "candles"])

        def call():
            if next(answers) == "limited":
                together.wait()
                raise RateLimited(-429, "rate limit")
            return "candles"

        try:
            got = pace.run(call)
        except DayBlocked as error:
            got = error
        with guard:
            results.append(got)

    threads = [threading.Thread(target=worker) for _ in range(WORKERS)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return results


def test_eight_rate_limit_answers_met_together_count_one_breach(tmp_path):
    pace = limiter(tmp_path, Clock(moving=False))
    assert burst(pace) == ["candles"] * WORKERS
    assert count(tmp_path) == 1


def test_two_bursts_apart_count_two_and_the_second_stops_every_worker(tmp_path):
    clock = Clock(moving=False)
    pace = limiter(tmp_path, clock)
    assert burst(pace) == ["candles"] * WORKERS
    clock.now += BACKOFF_SECONDS + 60
    stopped = burst(pace)
    assert len(stopped) == WORKERS
    assert all(isinstance(result, DayBlocked) for result in stopped)
    assert all(f"{STOP_AT_BREACHES} rate-limit breaches" in str(e) for e in stopped)
    assert count(tmp_path) == STOP_AT_BREACHES


def test_a_late_answer_to_a_request_started_before_the_breach_belongs_to_it(tmp_path):
    clock = Clock(moving=True)
    pace = limiter(tmp_path, clock)
    pace.breached(999.0)
    clock.now += BACKOFF_SECONDS + 30
    assert outcome(lambda: pace.breached(999.5)) is None
    assert count(tmp_path) == 1


def test_a_slot_that_falls_inside_a_pause_waits_for_the_pause_to_end(tmp_path):
    clock = Clock(moving=True)
    pace = limiter(tmp_path, clock)
    first = []
    pace.run(lambda: first.append(clock.now))
    moving = pace.sleep

    def answered_meanwhile(seconds):
        pace.sleep = moving
        pace.breached(first[0])
        moving(seconds)

    pace.sleep = answered_meanwhile
    starts = []
    pace.run(lambda: starts.append(clock.now))
    assert starts[0] >= first[0] + BACKOFF_SECONDS
    assert count(tmp_path) == 1


def test_a_worker_asleep_in_its_slot_when_the_run_stops_sends_nothing(tmp_path):
    clock = Clock(moving=True)
    pace = limiter(tmp_path, clock)
    pace.run(lambda: "first")

    def stopped_meanwhile(seconds):
        breaches = Breaches(tmp_path / "limits.json")
        while breaches.today(DAY) < STOP_AT_BREACHES:
            breaches.add(DAY)
        clock.sleep(seconds)

    pace.sleep = stopped_meanwhile
    calls = []
    with pytest.raises(DayBlocked):
        pace.run(lambda: calls.append(1))
    assert calls == []
