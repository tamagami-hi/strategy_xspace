import json
from datetime import date

from fyers_world import at, minutes
from tools.fyers.gaps import GapLog, missing_minutes, runs, weekdays_without

DAY = date(2026, 9, 2)


def test_every_session_minute_without_a_candle_is_listed_as_runs():
    skip = frozenset({at(DAY, 9, 15), at(DAY, 11, 0), at(DAY, 11, 1), at(DAY, 11, 2)})
    times = minutes([DAY], skip)
    assert missing_minutes(times, [DAY]) == {"2026-09-02": ["09:15", "11:00-11:02"]}


def test_a_whole_session_without_candles_is_one_run():
    assert missing_minutes([], [DAY]) == {"2026-09-02": ["09:15-15:29"]}


def test_candles_outside_the_session_neither_fill_nor_make_gaps():
    times = minutes([DAY]) + [at(DAY, 9, 0), at(DAY, 15, 35)]
    assert missing_minutes(times, [DAY]) == {}


def test_only_the_reference_trading_days_are_counted():
    sunday = date(2026, 9, 6)
    assert missing_minutes(minutes([DAY]), [DAY, sunday]) == {
        "2026-09-06": ["09:15-15:29"]
    }
    assert missing_minutes(minutes([DAY]), [DAY]) == {}


def test_runs_join_consecutive_minutes():
    first = at(DAY, 15, 27)
    assert runs([first, first + 60, first + 120]) == ["15:27-15:29"]
    assert runs([at(DAY, 10, 0), at(DAY, 10, 2)]) == ["10:00", "10:02"]


def test_weekdays_without_any_candle_are_listed_and_weekends_are_not():
    days_with = [date(2026, 9, 1), date(2026, 9, 3)]
    found = weekdays_without(days_with, date(2026, 9, 1), date(2026, 9, 7))
    assert found == [date(2026, 9, 2), date(2026, 9, 4), date(2026, 9, 7)]


def test_the_gap_log_keeps_one_json_line_per_entry(tmp_path):
    log = GapLog(tmp_path / "gaps.jsonl")
    log.record({"key": "a", "missing_minutes": 1})
    log.record({"key": "b", "missing_minutes": 2})
    lines = (tmp_path / "gaps.jsonl").read_text().splitlines()
    assert [json.loads(line)["key"] for line in lines] == ["a", "b"]


def test_a_candle_is_in_the_session_from_its_open_to_the_last_minute_before_the_close():
    from tools.fyers.ist import in_session

    assert in_session(at(DAY, 9, 15)) and in_session(at(DAY, 15, 29))
    assert not in_session(at(DAY, 9, 14)) and not in_session(at(DAY, 15, 30))
