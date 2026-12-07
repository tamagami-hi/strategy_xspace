from datetime import date, datetime, time, timedelta, timezone

import psycopg
from conftest import owner_of, set_hold

from ssp_worker.market_hours import Session, current, held, market_at, switched_on

IST = timezone(timedelta(hours=5, minutes=30))


def ist(year, month, day, hour, minute, second=0):
    return datetime(year, month, day, hour, minute, second, tzinfo=IST)


def seeded():
    rows = []
    for exchange in ("NSE", "BSE"):
        for close, effective in (
            (time(15, 30), date(2024, 10, 1)),
            (time(15, 40), date(2026, 8, 3)),
            (time(15, 45), date(2026, 12, 7)),
        ):
            rows.append(Session(exchange, time(9, 15), close, effective))
    return rows


def at(instant, sessions=None, holidays=()):
    return market_at(instant, seeded() if sessions is None else sessions, set(holidays))


def test_the_cases_fall_on_the_weekdays_they_name():
    assert date(2026, 10, 27).isoweekday() == 2
    assert date(2026, 7, 31).isoweekday() == 5
    assert date(2026, 8, 3).isoweekday() == 1
    assert date(2026, 12, 4).isoweekday() == 5
    assert date(2026, 12, 7).isoweekday() == 1
    assert date(2026, 10, 31).isoweekday() == 6
    assert date(2026, 11, 1).isoweekday() == 7
    assert date(2026, 11, 10).isoweekday() == 2


def test_the_session_opens_at_its_open_and_its_close_is_exclusive():
    before = at(ist(2026, 10, 27, 9, 14, 59))
    assert (before.state, before.trading_day, before.holds_work) == (
        "closed",
        True,
        False,
    )
    opened = at(ist(2026, 10, 27, 9, 15))
    assert (opened.state, opened.closes, opened.holds_work) == (
        "open",
        time(15, 40),
        True,
    )
    assert at(ist(2026, 10, 27, 15, 39, 59)).state == "open"
    assert at(ist(2026, 10, 27, 15, 40)).state == "closed"


def test_the_instant_is_read_in_ist_whatever_its_zone():
    utc = datetime(2026, 10, 27, 3, 45, tzinfo=timezone.utc)
    assert at(utc).state == "open"
    assert at(utc - timedelta(seconds=1)).state == "closed"


def test_a_session_row_takes_effect_on_its_date():
    assert at(ist(2026, 7, 31, 15, 35)).state == "closed"
    assert at(ist(2026, 7, 31, 15, 29)).closes == time(15, 30)
    assert at(ist(2026, 8, 3, 15, 35)).closes == time(15, 40)
    assert at(ist(2026, 12, 4, 15, 42)).state == "closed"
    assert at(ist(2026, 12, 7, 15, 42)).closes == time(15, 45)


def test_a_weekend_is_closed_and_no_trading_day_even_with_no_rows():
    for instant in (ist(2026, 10, 31, 11, 0), ist(2026, 11, 1, 11, 0)):
        hours = at(instant)
        assert (hours.state, hours.trading_day, hours.holds_work) == (
            "closed",
            False,
            False,
        )
    assert at(ist(2026, 10, 31, 11, 0), sessions=[]).state == "closed"


def test_a_holiday_for_both_exchanges_holds_nothing_and_for_one_still_holds():
    both = {(date(2026, 11, 10), "NSE"), (date(2026, 11, 10), "BSE")}
    hours = at(ist(2026, 11, 10, 11, 0), holidays=both)
    assert (hours.state, hours.trading_day) == ("closed", False)
    assert at(ist(2026, 11, 11, 11, 0), holidays=both).state == "open"
    for exchange in ("NSE", "BSE"):
        one = {(date(2026, 11, 10), exchange)}
        hours = at(ist(2026, 11, 10, 11, 0), holidays=one)
        assert (hours.state, hours.trading_day, hours.holds_work) == (
            "open",
            True,
            True,
        )


def test_a_trading_day_without_a_row_in_force_is_unknown_and_holds_all_day():
    nse_only = [row for row in seeded() if row.exchange == "NSE"]
    for hour in (8, 11, 20):
        hours = at(ist(2026, 10, 30, hour, 0), sessions=nse_only)
        assert (hours.state, hours.holds_work) == ("unknown", True)
    early = at(ist(2024, 9, 30, 11, 0))
    assert (early.state, early.holds_work) == ("unknown", True)


def test_the_latest_close_among_the_open_exchanges_is_the_close():
    later = seeded() + [Session("BSE", time(9, 15), time(15, 50), date(2026, 10, 26))]
    assert at(ist(2026, 10, 27, 15, 35), sessions=later).closes == time(15, 50)
    assert at(ist(2026, 10, 27, 15, 45), sessions=later).closes == time(15, 50)
    bse_off = {(date(2026, 10, 27), "BSE")}
    hours = at(ist(2026, 10, 27, 15, 45), sessions=later, holidays=bse_off)
    assert hours.state == "closed"


def test_the_rows_in_force_are_read_from_postgres_at_each_call(database):
    with psycopg.connect(database, autocommit=True) as connection:
        assert current(connection, ist(2026, 10, 30, 10, 0)).state == "open"
        owner = owner_of(connection)
        for exchange in ("NSE", "BSE"):
            connection.execute(
                "insert into exchange_holidays (date, exchange, description, source, "
                "entered_by, entered_at) values ('2026-10-30', %s, 'test', 'test', "
                "%s, now())",
                (exchange, owner),
            )
        assert current(connection, ist(2026, 10, 30, 10, 0)).state == "closed"
        connection.execute("delete from exchange_holidays where exchange = 'BSE'")
        assert current(connection, ist(2026, 10, 30, 10, 0)).state == "open"
        connection.execute("delete from market_sessions where exchange = 'BSE'")
        assert current(connection, ist(2026, 10, 30, 10, 0)).state == "unknown"


def test_the_hold_is_off_unless_its_setting_is_true(database):
    in_session = ist(2026, 10, 30, 10, 0)
    saturday = ist(2026, 10, 31, 10, 0)
    with psycopg.connect(database, autocommit=True) as connection:
        assert (switched_on(connection), held(connection, in_session)) == (False, False)
        set_hold(database, False)
        assert (switched_on(connection), held(connection, in_session)) == (False, False)
        set_hold(database, True)
        assert switched_on(connection)
        assert held(connection, in_session)
        assert not held(connection, saturday)
        connection.execute("delete from market_sessions where exchange = 'BSE'")
        assert held(connection, ist(2026, 10, 30, 20, 0))


def muhurat(exchange, day):
    return Session(exchange, time(18, 0), time(19, 15), day, day)


def test_a_special_session_on_a_sunday_holds_work_during_its_own_hours():
    sunday = date(2026, 11, 8)
    rows = seeded() + [muhurat("NSE", sunday), muhurat("BSE", sunday)]
    during = at(ist(2026, 11, 8, 18, 30), sessions=rows)
    assert (during.state, during.closes, during.trading_day) == (
        "open",
        time(19, 15),
        True,
    )
    assert at(ist(2026, 11, 8, 17, 59, 59), sessions=rows).state == "closed"
    assert at(ist(2026, 11, 8, 19, 15), sessions=rows).state == "closed"
    assert at(ist(2026, 11, 15, 18, 30), sessions=rows).trading_day is False


def test_a_special_session_on_a_weekday_stands_in_for_its_exchange_s_regular_hours():
    diwali = date(2026, 11, 10)
    both = {(diwali, "NSE"), (diwali, "BSE")}
    rows = seeded() + [muhurat("NSE", diwali)]
    assert at(ist(2026, 11, 10, 18, 30), sessions=rows, holidays=both).state == "open"
    assert at(ist(2026, 11, 10, 10, 0), sessions=rows, holidays=both).state == "closed"
    weekday = seeded() + [
        muhurat("NSE", date(2026, 10, 27)),
        muhurat("BSE", date(2026, 10, 27)),
    ]
    assert at(ist(2026, 10, 27, 11, 0), sessions=weekday).state == "closed"


def test_special_sessions_are_read_from_postgres_beside_the_regular_rows(database):
    with psycopg.connect(database, autocommit=True) as connection:
        owner = owner_of(connection)
        assert current(connection, ist(2026, 11, 8, 18, 30)).state == "closed"
        connection.execute(
            "insert into special_sessions (date, exchange, segment, open, close, label, source, "
            "entered_by, entered_at) values ('2026-11-08', 'NSE', 'fo', '18:00', '19:15', "
            "'Muhurat', 'NSE circular', %s, now())",
            (owner,),
        )
        hours = current(connection, ist(2026, 11, 8, 18, 30))
        assert (hours.state, hours.closes) == ("open", time(19, 15))
