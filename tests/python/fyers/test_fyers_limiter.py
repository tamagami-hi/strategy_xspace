import json
from bisect import bisect_left
from datetime import date
from itertools import pairwise

import pytest
from tools.fyers.answers import RateLimited
from tools.fyers.limiter import (
    BACKOFF_SECONDS,
    START_GAP_SECONDS,
    Breaches,
    DayBlocked,
    Limiter,
)

DAY = date(2026, 12, 3)


class FakeTime:
    def __init__(self):
        self.now = 1000.0
        self.slept = []

    def clock(self):
        return self.now

    def sleep(self, seconds):
        self.slept.append(seconds)
        self.now += seconds


def limiter(tmp_path, time, day=lambda: DAY):
    return Limiter(Breaches(tmp_path / "limits.json"), day, time.clock, time.sleep)


def test_calls_are_spaced_so_no_minute_holds_more_than_400(tmp_path):
    time = FakeTime()
    pace = limiter(tmp_path, time)
    starts = []
    for _ in range(1200):
        pace.run(lambda: starts.append(time.now))
    busiest = max(sum(1 for s in starts if t <= s < t + 60) for t in starts)
    assert busiest <= 400
    assert starts[-1] - starts[0] == pytest.approx(1199 * 0.15)


def capped(tmp_path, time, per_minute):
    return Limiter(
        Breaches(tmp_path / "limits.json"),
        lambda: DAY,
        time.clock,
        time.sleep,
        per_minute=per_minute,
    )


@pytest.mark.parametrize("per_minute", [300, 400, 500])
def test_no_two_starts_are_closer_than_the_start_gap_and_the_minute_cap_holds(
    tmp_path, per_minute
):
    time = FakeTime()
    pace = capped(tmp_path, time, per_minute)
    starts = []
    for _ in range(3 * per_minute):
        pace.run(lambda: starts.append(time.now))
    gaps = [later - earlier for earlier, later in pairwise(starts)]
    assert min(gaps) >= START_GAP_SECONDS - 1e-9
    busiest = max(bisect_left(starts, t + 60) - n for n, t in enumerate(starts))
    assert busiest <= per_minute
    assert busiest <= 60 / START_GAP_SECONDS


def test_eight_workers_take_slots_at_least_the_start_gap_apart(tmp_path):
    import threading
    import time as real

    still = FakeTime()
    slots = []
    guard = threading.Lock()

    def yielding_sleep(seconds):
        with guard:
            slots.append(seconds)
        real.sleep(0.001)

    pace = capped(tmp_path, still, 500)
    pace.sleep = yielding_sleep

    def worker():
        for _ in range(20):
            pace.run(lambda: "candles")

    threads = [threading.Thread(target=worker) for _ in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    expected = [round(START_GAP_SECONDS * n, 6) for n in range(1, 160)]
    assert sorted(round(s, 6) for s in slots) == expected


def test_a_rate_limit_answer_waits_out_the_minute_and_tries_again(tmp_path):
    time = FakeTime()
    pace = limiter(tmp_path, time)
    answers = iter([RateLimited(-429, "rate limit"), "candles"])

    def call():
        value = next(answers)
        if isinstance(value, Exception):
            raise value
        return value

    assert pace.run(call) == "candles"
    assert BACKOFF_SECONDS in time.slept
    assert BACKOFF_SECONDS > 60
    saved = json.loads((tmp_path / "limits.json").read_text())
    assert saved == {"date": "2026-12-03", "count": 1}


def test_the_second_rate_limit_answer_of_the_day_stops_the_run(tmp_path):
    time = FakeTime()
    pace = limiter(tmp_path, time)
    calls = []

    def call():
        calls.append(1)
        raise RateLimited(-429, "rate limit")

    with pytest.raises(DayBlocked, match="tomorrow"):
        pace.run(call)
    assert len(calls) == 2
    assert Breaches(tmp_path / "limits.json").today(DAY) == 2


def test_a_run_on_a_day_with_two_breaches_is_refused_before_any_call(tmp_path):
    (tmp_path / "limits.json").write_text(
        json.dumps({"date": "2026-12-03", "count": 2})
    )
    pace = limiter(tmp_path, FakeTime())
    calls = []
    with pytest.raises(DayBlocked):
        pace.run(lambda: calls.append(1))
    assert calls == []


def test_breaches_of_an_earlier_day_do_not_count(tmp_path):
    (tmp_path / "limits.json").write_text(
        json.dumps({"date": "2026-12-02", "count": 2})
    )
    pace = limiter(tmp_path, FakeTime())
    assert pace.run(lambda: "ok") == "ok"
    assert Breaches(tmp_path / "limits.json").today(DAY) == 0


def test_other_errors_pass_through_without_counting_a_breach(tmp_path):
    pace = limiter(tmp_path, FakeTime())

    def call():
        raise ValueError("boom")

    with pytest.raises(ValueError):
        pace.run(call)
    assert Breaches(tmp_path / "limits.json").today(DAY) == 0


def test_workers_sharing_one_limiter_each_take_their_own_slot(tmp_path):
    import threading
    import time as real

    still = FakeTime()
    slots = []
    guard = threading.Lock()

    def yielding_sleep(seconds):
        with guard:
            slots.append(seconds)
        real.sleep(0.001)

    pace = limiter(tmp_path, still)
    pace.sleep = yielding_sleep

    def worker():
        for _ in range(20):
            pace.run(lambda: "candles")

    threads = [threading.Thread(target=worker) for _ in range(6)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    expected = [round(0.15 * n, 6) for n in range(1, 120)]
    assert sorted(round(s, 6) for s in slots) == expected


def test_rate_limit_answers_met_together_count_as_one_breach(tmp_path):
    import threading

    still = FakeTime()
    still.sleep = still.slept.append
    pace = limiter(tmp_path, still)
    both = threading.Barrier(2)
    results = []

    def worker():
        answers = iter(["limited", "candles"])

        def call():
            if next(answers) == "limited":
                both.wait()
                raise RateLimited(-429, "rate limit")
            return "candles"

        try:
            results.append(pace.run(call))
        except DayBlocked as error:
            results.append(error)

    threads = [threading.Thread(target=worker) for _ in range(2)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == ["candles", "candles"]
    saved = json.loads((tmp_path / "limits.json").read_text())
    assert saved == {"date": "2026-12-03", "count": 1}


def daily_limiter(tmp_path, time, count, day=DAY):
    from tools.fyers.limiter import Daily

    (tmp_path / "requests.json").write_text(
        json.dumps({"date": day.isoformat(), "count": count})
    )
    return Limiter(
        Breaches(tmp_path / "limits.json"),
        lambda: DAY,
        time.clock,
        time.sleep,
        daily=Daily(tmp_path / "requests.json"),
    )


def test_the_run_stops_cleanly_before_fyers_daily_cap(tmp_path):
    from tools.fyers.limiter import DAILY_STOP

    pace = daily_limiter(tmp_path, FakeTime(), DAILY_STOP - 1)
    assert pace.run(lambda: "ok") == "ok"
    calls = []
    with pytest.raises(DayBlocked, match="490000 requests today"):
        pace.run(lambda: calls.append(1))
    assert calls == []
    saved = json.loads((tmp_path / "requests.json").read_text())
    assert saved == {"date": "2026-12-03", "count": DAILY_STOP}
    assert DAILY_STOP < 500_000


def test_every_request_is_counted_for_the_day_and_a_new_day_starts_at_zero(tmp_path):
    pace = daily_limiter(tmp_path, FakeTime(), 7, day=date(2026, 12, 2))
    pace.run(lambda: "ok")
    pace.run(lambda: "ok")
    saved = json.loads((tmp_path / "requests.json").read_text())
    assert saved == {"date": "2026-12-03", "count": 2}
