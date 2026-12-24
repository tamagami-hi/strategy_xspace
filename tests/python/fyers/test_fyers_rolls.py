from datetime import date

from tools.fyers.ist import day_end, day_start
from tools.fyers.kept import Kept
from tools.fyers.rolls import listed_once, own_since

NOV, DEC, JAN = date(2026, 11, 23), date(2026, 12, 29), date(2027, 1, 25)
ROLLED = date(2026, 11, 24)
EXPIRIES = {date(2026, 10, 27), NOV, DEC, JAN}


def item(symbol, expiry, first, last, endpoint="history-oi"):
    key = f"1MIN/{endpoint}/{symbol}/{expiry}/{first}"
    ends = (day_start(first), day_end(last))
    return Kept(key, endpoint, "NSE:X-EQ", expiry, symbol, *ends)


def live(first, last, symbol="NSE:X27JANFUT", expiry=JAN):
    return item(symbol, expiry, first, last)


def test_a_live_future_is_its_own_contract_only_after_the_last_expiry_before_it():
    newest = live(date(2026, 8, 25), date(2026, 12, 2))
    older = live(date(2026, 5, 17), date(2026, 8, 24))
    since = own_since([newest, older], EXPIRIES)
    assert since == {newest.key: ROLLED, older.key: ROLLED}


def test_an_answer_fetched_after_another_expiry_is_read_from_that_one():
    walked = live(date(2026, 8, 25), date(2026, 12, 2))
    before = live(date(2026, 12, 3), date(2026, 12, 24))
    after = live(date(2026, 12, 25), date(2027, 1, 5))
    since = own_since([walked, before, after], EXPIRIES)
    assert since == {
        walked.key: ROLLED,
        before.key: ROLLED,
        after.key: date(2026, 12, 30),
    }


def test_an_answer_that_ends_on_an_expiry_day_counts_that_day_as_the_older_contracts():
    ends = live(date(2026, 12, 3), DEC)
    assert own_since([ends], EXPIRIES) == {ends.key: date(2026, 12, 30)}


def test_expired_contracts_and_options_are_their_own_from_their_first_candle():
    gone = item("NSE:X26NOVFUT", NOV, date(2026, 8, 25), NOV, "expired")
    option = item("NSE:X27JAN100CE", JAN, date(2026, 8, 25), date(2026, 12, 2))
    assert own_since([gone, option], EXPIRIES) == {}


def test_a_commodity_with_no_expiry_behind_it_has_only_its_own_candles():
    first = live(date(2026, 12, 3), date(2026, 12, 24))
    assert own_since([first], {JAN}) == {}


def test_a_contract_listed_under_two_expiries_takes_the_day_it_last_traded():
    early, late = date(2023, 6, 28), date(2023, 6, 29)
    one, two, quiet = "NSE:X23JUNFUT", "NSE:X23JUN100CE", "NSE:X23JUN900CE"
    names = {s: (early, late) for s in (one, two, quiet)} | {"NSE:X23JULFUT": (NOV,)}
    traded = {one: day_start(early) + 40_000, two: day_start(date(2023, 6, 20))}
    assert listed_once(names, traded) == {
        one: early,
        two: early,
        quiet: early,
        "NSE:X23JULFUT": NOV,
    }
    traded[two] = day_start(late) + 40_000
    assert set(listed_once(names, traded).values()) == {late, NOV}


def test_a_contract_that_traded_after_every_expiry_it_is_listed_under_takes_the_last():
    names = {"MCX:X25NOVFUT": (date(2025, 11, 19), date(2025, 11, 28))}
    traded = {"MCX:X25NOVFUT": day_start(date(2025, 12, 1))}
    assert listed_once(names, traded) == {"MCX:X25NOVFUT": date(2025, 11, 28)}
