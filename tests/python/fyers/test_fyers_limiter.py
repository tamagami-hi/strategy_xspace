import json
from datetime import date

import pytest
from tools.fyers.answers import RateLimited
from tools.fyers.limiter import BACKOFF_SECONDS, Breaches, DayBlocked, Limiter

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
