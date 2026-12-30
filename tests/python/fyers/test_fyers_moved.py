from datetime import date

import pytest
from fyers_chains import NIFTY, SENSEX, Plain, keep_expiries, read_chain_day
from fyers_moved import (
    FRIDAY,
    HOLIDAY,
    LIVE,
    MONDAY,
    MOVED,
    OLD,
    THURSDAY,
    TUESDAY,
    WEDNESDAY,
    WEEK,
    december,
    keep_list,
    keep_masters,
    keep_option,
    keep_spots,
    master_row,
    raw_files,
    sensex,
)
from fyers_wide import MASTERS

from tools.fyers.frames import write_frames
from tools.fyers.kept import kept_index
from tools.fyers.ladder import STEPS
from tools.fyers.moved import named_for, named_in
from tools.fyers.names import month_of
from tools.fyers.rawstore import Raw

ONE = [master_row(december(LIVE[3]), THURSDAY)]
NEXT = date(2027, 1, 5)
LIVE_FROM = date(2026, 10, 1)


def frames(out, first=MONDAY, last=TUESDAY, numbers=(1,)):
    said = []
    raw = Raw(out, Plain())
    args = (raw, out, MASTERS, numbers, STEPS[0], first, last, Plain(), said.append)
    write_frames(*args)
    return said


def chain(out, day, place=("BSE", "SENSEX")):
    header, held = read_chain_day(out, *place, day)
    return header.expiry_date, [strike // 100 for strike in held[0].strikes]


@pytest.fixture
def raw(tmp_path):
    return sensex(Raw(tmp_path, Plain()))


def test_contracts_moved_to_a_later_day_are_that_expirys_and_the_old_date_is_none(
    raw, tmp_path
):
    keep_masters(raw, ONE)
    before = raw_files(tmp_path)
    said = frames(tmp_path, first=FRIDAY)
    for day in (MONDAY, TUESDAY):
        assert chain(tmp_path, day) == (f"{THURSDAY}", list(LIVE))
    assert chain(tmp_path, FRIDAY) == (f"{WEEK}", [80_000])
    sensex_lines = [line for line in said if "SENSEX" in line and "no expiry" in line]
    assert sensex_lines == [
        f"1MIN CHAIN BSE SENSEX: {day} is no expiry: {MOVED}"
        for day in (HOLIDAY, TUESDAY)
    ]
    assert raw_files(tmp_path) == before


def test_a_range_that_meets_no_such_date_says_nothing_of_it(raw, tmp_path):
    keep_masters(raw, ONE)
    assert not [
        line for line in frames(tmp_path, FRIDAY, FRIDAY) if "no expiry" in line
    ]


def test_without_a_master_that_names_them_the_lists_date_stands(raw, tmp_path):
    assert not [line for line in frames(tmp_path) if "no expiry" in line]
    assert chain(tmp_path, MONDAY) == (f"{TUESDAY}", [OLD[1]])


def test_the_newest_master_that_names_a_contract_decides(raw, tmp_path):
    early = [master_row(december(s), TUESDAY) for s in LIVE]
    keep_masters(raw, early)
    keep_masters(raw, ONE, day=WEDNESDAY)
    frames(tmp_path)
    assert chain(tmp_path, MONDAY) == (f"{THURSDAY}", list(LIVE))


def test_a_month_a_master_names_under_two_days_places_only_the_named(tmp_path):
    raw = Raw(tmp_path, Plain())
    rows = [
        master_row(december(80_000), THURSDAY),
        master_row(december(80_100), TUESDAY),
    ]
    keep_masters(raw, rows)
    named = named_in(raw)
    strikes = (80_000, 80_100, 80_200)
    assert [named.expiry(december(s)) for s in strikes] == [THURSDAY, TUESDAY, None]


def test_a_weekly_contract_follows_only_its_own_name_and_a_future_its_month(tmp_path):
    raw = Raw(tmp_path, Plain())
    weekly, future = "BSE:SENSEX2710780000CE", "BSE:SENSEX26DECFUT"
    keep_masters(raw, [master_row(weekly, NEXT), master_row(future, THURSDAY, kind=11)])
    named = named_in(raw)
    assert (named.expiry(weekly), named.expiry(future)) == (NEXT, THURSDAY)
    assert named.expiry("BSE:SENSEX2710780100CE") is None
    assert named.expiry(december(80_000)) == THURSDAY


@pytest.mark.parametrize(
    ("symbol", "month"),
    [
        ("BSE:SENSEX26DEC58000CE", "BSE:SENSEX26DEC"),
        ("NSE:360ONE26DEC1000.5PE", "NSE:360ONE26DEC"),
        ("NSE:NIFTYNXT5026DEC60000CE", "NSE:NIFTYNXT5026DEC"),
        ("BSE:SENSEX2612482000CE", None),
        ("BSE:SENSEX26DECFUT", "BSE:SENSEX26DEC"),
        ("BSE:SENSEX26DEC", None),
        ("NSE:SBIN-EQ", None),
    ],
)
def test_a_monthly_contracts_name_holds_its_month_and_no_day(symbol, month):
    assert month_of(symbol) == month


def test_an_answer_keeps_its_key_and_only_its_expiry_changes(raw):
    keep_masters(raw, ONE)
    index = kept_index(raw, STEPS[0])
    named = named_for(raw, SENSEX, index, (MONDAY, TUESDAY))
    for was, item in zip(index, map(named.placed, index), strict=True):
        assert (was.key, was.symbol, was.start) == (item.key, item.symbol, item.start)
        assert item.expiry == (THURSDAY if "26DEC" in item.symbol else was.expiry)


def test_a_date_that_keeps_a_contract_of_its_own_stays_an_expiry(raw, tmp_path):
    keep_masters(raw, ONE)
    keep_option(raw, "BSE:SENSEX26D2979000CE", TUESDAY, (FRIDAY, MONDAY, TUESDAY))
    assert not [line for line in frames(tmp_path) if "no expiry" in line]
    assert chain(tmp_path, MONDAY) == (f"{TUESDAY}", [79_000])


def nifty(raw, listed, *more):
    keep_spots(raw, (WEDNESDAY,), NIFTY, 25_040.0)
    keep_expiries(raw, NIFTY, [TUESDAY, THURSDAY])
    for strike in (25_000, 25_100):
        keep_option(raw, f"NSE:NIFTY26DEC{strike}CE", TUESDAY, (TUESDAY,), NIFTY)
        keep_option(raw, f"NSE:NIFTY27105{strike}CE", NEXT, (WEDNESDAY,), NIFTY)
    rows = [master_row("NSE:NIFTY26DEC25000CE", TUESDAY, "NSE_FO"), *more]
    keep_masters(raw, rows, name="NSE_FO")
    if listed is not None:
        keep_list(raw, NIFTY, THURSDAY, listed)


def test_a_listed_date_whose_every_listed_contract_is_anothers_is_no_expiry(tmp_path):
    nifty(Raw(tmp_path, Plain()), ["NSE:NIFTY26DEC20000CE", "NSE:NIFTY26DEC30000PE"])
    said = frames(tmp_path, WEDNESDAY, WEDNESDAY)
    assert chain(tmp_path, WEDNESDAY, ("NSE", "NIFTY"))[0] == f"{NEXT}"
    assert (
        f"1MIN CHAIN NSE NIFTY: {THURSDAY} is no expiry: the symbol masters name its "
        f"contracts under {TUESDAY}"
    ) in said


@pytest.mark.parametrize(
    "listed",
    [None, [], ["NSE:NIFTY26DEC20000CE", "NSE:NIFTY26D3120000CE"]],
    ids=["no list kept", "an empty list", "one contract no master names"],
)
def test_a_listed_date_that_may_have_contracts_of_its_own_stays(tmp_path, listed):
    nifty(Raw(tmp_path, Plain()), listed)
    said = frames(tmp_path, WEDNESDAY, WEDNESDAY)
    assert not (tmp_path / "1MIN/CHAIN/NSE/NIFTY").exists()
    assert any("the nearest expiry has no kept option answers" in line for line in said)


def test_so_does_one_with_a_contract_the_masters_name_under_it(tmp_path):
    own = "NSE:NIFTY26D3120000CE"
    row = master_row(own, THURSDAY, "NSE_FO")
    nifty(Raw(tmp_path, Plain()), ["NSE:NIFTY26DEC20000CE", own], row)
    said = frames(tmp_path, WEDNESDAY, WEDNESDAY)
    assert any("the nearest expiry has no kept option answers" in line for line in said)


def test_a_contract_list_that_cannot_be_read_moves_nothing(tmp_path):
    raw = Raw(tmp_path, Plain())
    nifty(raw, None)
    raw.keep(f"lists/contracts/{NIFTY}/{THURSDAY}", '{"s": "ok"}', "ok", 0)
    said = frames(tmp_path, WEDNESDAY, WEDNESDAY)
    assert any("the nearest expiry has no kept option answers" in line for line in said)


def test_a_live_futures_days_are_not_cut_at_a_date_that_is_no_expiry(raw, tmp_path):
    keep_masters(raw, ONE)
    keep_expiries(raw, SENSEX, [WEEK, HOLIDAY, TUESDAY], (HOLIDAY, TUESDAY))
    asked = {"endpoint": "history-oi", "window": (LIVE_FROM, TUESDAY)}
    keep_option(raw, "BSE:SENSEX26DECFUT", THURSDAY, (MONDAY, TUESDAY), **asked)
    frames(tmp_path)
    folder = tmp_path / "1MIN/FUTURES/BSE/SENSEX/2026"
    assert [p.stem for p in sorted(folder.iterdir())] == [f"{MONDAY}", f"{TUESDAY}"]
