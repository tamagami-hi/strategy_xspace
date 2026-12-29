import os
import re
from datetime import date, datetime

import pytest
from fyers_world import minutes, weekdays
from test_fyers_cli import Plain
from test_fyers_topup import (
    EXPIRED,
    HISTORY,
    MONTHLY,
    NEW_DAY,
    NIFTY,
    asked,
    downloaded,
    later_world,
    on,
)
from tools.fyers.ist import IST, day_end, day_start
from tools.fyers.rawstore import Raw
from tools.fyers.topup import whole_window

LISTED, EXPIRY = date(2026, 9, 30), date(2026, 12, 29)
WHOLE = (day_start(date(2026, 9, 21)), day_end(EXPIRY))
OPTION = "NSE:NIFTY26DEC25000CE"
SENSEX, WEEKLY_CALL = "BSE:SENSEX-INDEX", "BSE:SENSEX2612482000CE"
BEFORE = datetime(2026, 12, 11, 20, 0, tzinfo=IST)
EXPIRY_EVENING = datetime(2026, 12, 29, 20, 0, tzinfo=IST)
DAY_AFTER = datetime(2026, 12, 30, 20, 0, tzinfo=IST)
NEW_YEAR = datetime(2027, 1, 1, 20, 0, tzinfo=IST)


def expired_world():
    wide = later_world()
    life = minutes(weekdays(LISTED, EXPIRY))
    wide.expired.update({(MONTHLY, "1"): life, (OPTION, "1"): life})
    wide.expiries[NIFTY]["futures"].append(f"{EXPIRY}")
    wide.expiries[NIFTY]["options"].append(f"{EXPIRY}")
    wide.contracts[(NIFTY, f"{EXPIRY}")] = {"futures": [MONTHLY], "options": [OPTION]}
    wide.expiries[SENSEX] = {"options": ["2026-12-04"], "futures": []}
    wide.contracts[(SENSEX, "2026-12-04")] = {"futures": [], "options": [WEEKLY_CALL]}
    return wide


def topped(run, now, *argv):
    on(run, now)
    wide = expired_world()
    run.send = wide.send
    run.lines.clear()
    assert run("topup", "--stage", "1", *argv) == 0, run.text
    return wide


def counted(run, now):
    on(run, now)
    run.send = run.no_network
    run.lines.clear()
    assert run("topup", "--stage", "1", "--dry-run") == 0, run.text
    return int(re.search(r"Stage 1: ~(\d+) requests", run.text)[1])


def candle_calls(wide):
    return [q["symbol"] for path, q in wide.calls if path in (HISTORY, EXPIRED)]


def keep_part(run, symbol, first, last):
    window = f"{day_start(first)}-{day_end(last)}"
    key = f"1MIN/expired/{NIFTY}/{EXPIRY}/{symbol}/{window}"
    raw, stamp = Raw(run.out, Plain()), NEW_YEAR.timestamp()
    raw.keep(key, '{"s": "no_data", "candles": []}', "no_data", 0)
    os.utime(raw.path(key), (stamp, stamp))


def test_a_future_that_has_expired_is_asked_for_its_whole_life_and_only_once(tmp_path):
    run = downloaded(tmp_path)
    topped(run, BEFORE)
    wide = topped(run, DAY_AFTER)
    assert asked(wide, EXPIRED, MONTHLY) == [WHOLE]
    assert asked(wide, HISTORY, MONTHLY) == []
    for later in (DAY_AFTER, NEW_YEAR):
        assert MONTHLY not in candle_calls(topped(run, later))


def test_an_expired_answer_of_its_last_days_alone_does_not_stand_for_the_whole(
    tmp_path,
):
    run = downloaded(tmp_path)
    keep_part(run, MONTHLY, date(2026, 12, 3), EXPIRY)
    assert asked(topped(run, DAY_AFTER), EXPIRED, MONTHLY) == [WHOLE]


def test_an_expired_option_is_still_asked_only_from_where_its_answers_end(tmp_path):
    run = downloaded(tmp_path)
    keep_part(run, OPTION, date(2026, 9, 21), NEW_DAY)
    wide = topped(run, DAY_AFTER)
    assert asked(wide, EXPIRED, OPTION) == [(day_end(NEW_DAY) + 1, day_end(EXPIRY))]


def test_the_dry_run_counts_the_requests_the_run_makes(tmp_path):
    run = downloaded(tmp_path)
    keep_part(run, OPTION, date(2026, 9, 21), NEW_DAY)
    for now in (BEFORE, EXPIRY_EVENING, DAY_AFTER, NEW_YEAR):
        count = counted(run, now)
        assert count == len(candle_calls(topped(run, now))), now


@pytest.mark.parametrize(
    ("underlying", "expiry", "first"),
    [
        ("NSE:SBIN-EQ", date(2026, 12, 29), date(2026, 9, 21)),
        ("NSE:SBIN-EQ", date(2018, 10, 25), date(2018, 10, 10)),
        ("BSE:SENSEX-INDEX", date(2023, 9, 1), date(2023, 8, 7)),
    ],
)
def test_the_whole_life_begins_no_earlier_than_fyers_has_the_exchange(
    underlying, expiry, first
):
    assert whole_window(underlying, expiry) == (day_start(first), day_end(expiry))
