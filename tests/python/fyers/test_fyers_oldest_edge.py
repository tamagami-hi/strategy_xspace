from datetime import date, timedelta
from itertools import pairwise

from fyers_walls import (
    INVALID_INPUT,
    SERVER_ERROR,
    TODAY,
    VIX,
    YESTERDAY,
    Walled,
    asked,
    blocks,
    cover_file,
    minutes_from,
    run,
    spot_windows,
    vix_world,
)
from fyers_world import weekdays
from tools.fyers.ist import day_start, ist_day
from tools.fyers.ladder import STEPS

SINCE = date(2025, 12, 1)
EDGE = date(2026, 3, 18)
DAILY_FROM = date(2025, 1, 1)
WINDOWS = spot_windows(4)
DAYS_IN_A_WINDOW_BISECTED = 7


def edged(body: dict = INVALID_INPUT) -> Walled:
    wide = vix_world(SINCE)
    wide.history[(VIX, "1D")] = [day_start(d) for d in weekdays(DAILY_FROM, YESTERDAY)]
    return Walled(wide, minutes_from(VIX, EDGE, body))


def chained(windows: list) -> bool:
    return all(newer[0] == older[1] + 1 for newer, older in pairwise(windows))


def test_the_refused_oldest_window_is_split_to_find_fyers_first_minute_day(tmp_path):
    fyers = edged()
    run(fyers.send, tmp_path)
    cover = cover_file(tmp_path)["steps"][0]
    assert cover["stopped"] == "start"
    assert ist_day(cover["first"]) == EDGE
    assert cover["windows"][-1][0] == day_start(EDGE) and chained(cover["windows"])
    served = [t for t in fyers.wide.history[(VIX, "1")] if t >= day_start(EDGE)]
    assert sum(w[2] for w in cover["windows"]) == len(served)
    asks = asked(fyers.calls, VIX)
    assert asks[:4] == WINDOWS
    assert 4 < len(asks) <= 4 + DAYS_IN_A_WINDOW_BISECTED
    again = edged()
    run(again.send, tmp_path)
    assert asked(again.calls, VIX) == []


def test_the_coarser_steps_run_before_fyers_first_minute_day(tmp_path):
    fyers = edged()
    run(fyers.send, tmp_path, steps=STEPS)
    record = cover_file(tmp_path)
    covers = {cover["step"]: cover for cover in record["steps"]}
    assert list(covers) == [step.name for step in STEPS]
    assert covers["1MIN"]["stopped"] == "start"
    day = covers["1DAY"]
    assert day["first"] == day_start(DAILY_FROM) and day["stopped"] == "empty"
    assert all(window[1] < day_start(EDGE) for window in day["windows"])
    assert asked(fyers.calls, VIX, "1M")
    assert len(asked(fyers.calls, VIX, "3")) == 4


def test_a_refusal_with_older_history_behind_it_still_stops_the_walk(tmp_path):
    fyers = Walled(vix_world(date(2026, 3, 2)), blocks(VIX, WINDOWS[1], INVALID_INPUT))
    run(fyers.send, tmp_path, steps=STEPS)
    record = cover_file(tmp_path)
    assert [c["step"] for c in record["steps"]] == ["1MIN"]
    cover = record["steps"][0]
    assert cover["stopped"] == "refused"
    assert [tuple(w[:2]) for w in cover["windows"]] == WINDOWS[:1]
    assert record["gaps"]["1MIN"]["from"] == "2026-08-25"
    assert asked(fyers.calls, VIX) == WINDOWS[:3]
    assert asked(fyers.calls, VIX, "1D") == []


def test_a_walk_refused_at_the_oldest_window_before_finds_its_first_day_next(
    tmp_path,
):
    run(edged(SERVER_ERROR).send, tmp_path)
    before = cover_file(tmp_path)["steps"][0]
    assert before["stopped"] == "refused" and len(before["windows"]) == 2
    fyers = edged()
    run(fyers.send, tmp_path)
    assert asked(fyers.calls, VIX)[:2] == WINDOWS[2:]
    record = cover_file(tmp_path)
    assert record["steps"][0]["stopped"] == "start"
    assert record["gaps"]["1MIN"]["from"] == EDGE.isoformat()
    assert record["gaps"]["1MIN"]["to"] == YESTERDAY.isoformat()


def test_a_symbol_refused_from_its_newest_window_stays_refused(tmp_path):
    fyers = Walled(vix_world(SINCE), minutes_from(VIX, TODAY + timedelta(days=1)))
    run(fyers.send, tmp_path, steps=STEPS)
    record = cover_file(tmp_path)
    assert [(c["step"], c["stopped"], c["windows"]) for c in record["steps"]] == [
        ("1MIN", "refused", [])
    ]
    newest_day = (day_start(YESTERDAY), WINDOWS[0][1])
    assert asked(fyers.calls, VIX) == [WINDOWS[0], WINDOWS[1], newest_day]
