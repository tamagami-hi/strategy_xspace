from datetime import date

from test_fyers_progress import DAY, downloaded, drop_checkpoint, on, snapshot
from tools.fyers.progress_days import state
from tools.fyers.progress_page import PAGE

FYERS_FAILS = "f"
KEPT_BEFORE_VIX = date(2026, 8, 3)
MONDAY = date(2025, 6, 2).toordinal()
MARKS = ("c", "p", "n", FYERS_FAILS)


def test_a_day_whose_only_missing_window_fyers_refuses_gets_its_own_mark(tmp_path):
    snap = snapshot(downloaded(tmp_path, refuse_vix=True))
    assert on(snap, "1", DAY, "done") > 0
    assert on(snap, "1", DAY, "pending") == on(snap, "1", DAY, "refused") == 1
    assert on(snap, "1", DAY) == FYERS_FAILS
    assert on(snap, "all", DAY) == "p"


def test_a_day_with_one_window_still_to_download_stays_partial(tmp_path):
    out = downloaded(tmp_path, refuse_vix=True)
    drop_checkpoint(out, "NSE:NIFTY26D0125100PE/")
    snap = snapshot(out)
    assert on(snap, "1", DAY, "refused") == 1
    assert on(snap, "1", DAY, "pending") == 2
    assert on(snap, "1", DAY) == "p"


def test_a_fully_kept_day_stays_complete_beside_refused_days(tmp_path):
    snap = snapshot(downloaded(tmp_path, refuse_vix=True))
    assert on(snap, "1", KEPT_BEFORE_VIX, "pending") == 0
    assert on(snap, "1", KEPT_BEFORE_VIX) == "c"
    assert on(snapshot(downloaded(tmp_path / "all_kept")), "1", DAY) == "c"


def test_a_day_with_nothing_kept_and_only_refused_windows_is_not_grey():
    assert state(MONDAY, 0, 2, 2, frozenset()) == FYERS_FAILS
    assert state(MONDAY, 0, 2, 1, frozenset()) == "n"
    assert state(MONDAY, 0, 0, 0, frozenset()) == "."
    assert state(MONDAY, 3, 0, 0, frozenset({MONDAY})) == "h"


def test_every_mark_has_a_colour_and_a_legend_line():
    for mark in MARKS:
        assert f".{mark} {{ background:" in PAGE
        assert f'<i class="sw {mark}"></i>' in PAGE
