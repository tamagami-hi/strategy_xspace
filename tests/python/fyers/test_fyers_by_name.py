import re
from datetime import date

from fyers_wide import TODAY
from test_fyers_cli import Plain
from test_fyers_expired_futures import WHOLE, candle_calls
from test_fyers_too_early import (
    BEFORE,
    CALL,
    FILLED,
    MONTH,
    NIGHT,
    PUT,
    WEEK,
    WHOLE_DAY,
    asked,
    market,
    night,
    run,
)
from test_fyers_topup import MONTHLY, NIFTY
from tools.fyers.ist import day_end, day_start
from tools.fyers.rawstore import Raw

__all__ = ["run"]
LACK = "expired contracts held while they were live; they are asked by name"


def listing(options=(CALL, PUT), futures=(MONTHLY,), expiry=WEEK):
    wide = market(expiry, expiry)
    wide.contracts[(NIFTY, f"{WEEK}")]["options"] = list(options)
    wide.contracts[(NIFTY, f"{MONTH}")]["futures"] = list(futures)
    return wide


def test_a_contract_held_live_that_fyers_list_lacks_is_asked_by_its_name(run):
    wide = night(run, FILLED, listing(options=(CALL,)))
    window = [(day_start(TODAY), day_end(WEEK))]
    assert [asked(wide, s) for s in (CALL, PUT)] == [window, window]
    assert f"{NIFTY}: FYERS' lists lack 1 {LACK}" in run.lines
    again = night(run, FILLED.replace(day=11), listing(options=(CALL,)))
    assert [asked(again, s) for s in (CALL, PUT)] == [[], []]
    assert LACK not in run.text


def test_so_are_those_of_an_expiry_fyers_does_not_list_at_all(run):
    wide = listing()
    wide.expiries[NIFTY]["options"].remove(f"{WEEK}")
    night(run, FILLED, wide)
    assert all(asked(wide, s) for s in (CALL, PUT)), run.text
    assert f"{NIFTY}: FYERS' lists lack 2 {LACK}" in run.lines


def test_an_unlisted_future_is_asked_whole_from_the_expired_route(run):
    wide = night(run, NIGHT.replace(day=30, hour=17), listing(futures=(), expiry=MONTH))
    assert asked(wide, MONTHLY) == [WHOLE]
    greeks = [q for _, q in wide.calls if "include_greeks" in q]
    assert MONTHLY not in {q["symbol"] for q in greeks}


def test_one_asked_by_name_in_the_night_is_asked_again_for_its_expiry_day(run):
    early = market(WEEK, BEFORE)
    early.contracts[(NIFTY, f"{WEEK}")]["options"] = [CALL]
    night(run, NIGHT, early)
    again = night(run, FILLED, listing(options=(CALL,)))
    assert [asked(again, s) for s in (CALL, PUT)] == [[WHOLE_DAY], [WHOLE_DAY]]


def test_another_stage_and_a_commodity_are_left_to_their_own(run):
    place = f"MCX:CRUDEOIL/{WEEK}/MCX:CRUDEOIL26DECFUT"
    window = f"{day_start(TODAY)}-{day_end(date(2026, 12, 4))}"
    Raw(run.out, Plain()).keep(
        f"1MIN/history-oi/{place}/{window}", '{"s": "no_data"}', "no_data", 0
    )
    other = night(run, FILLED, listing(options=()), stage="2")
    assert [asked(other, s) for s in (CALL, PUT)] == [[], []]
    first = night(run, FILLED, listing(options=()))
    assert "MCX:CRUDEOIL26DECFUT" not in candle_calls(first)
    assert all(asked(first, s) for s in (CALL, PUT))


def test_the_dry_run_counts_them_whether_they_are_listed_or_not(run):
    def counted():
        run.lines.clear()
        assert run("topup", "--stage", "1", "--dry-run") == 0, run.text
        return int(re.search(r"Stage 1: ~(\d+) requests", run.text)[1])

    night(run, FILLED, listing(), "--to", f"{BEFORE}")
    before = counted()
    wide = night(run, FILLED, listing(options=()))
    assert {CALL, PUT} <= set(candle_calls(wide))
    assert before == len(candle_calls(wide))
