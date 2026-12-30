from datetime import date

import pytest
from fyers_chains import SENSEX, Plain, keep_expiries, read_chain_day
from fyers_fno import CRUDE, Counted, fno, read_day
from fyers_moved import keep_masters, keep_option, keep_spots, master_row
from fyers_wide import MASTERS

from tools.fyers.fnorecords import Range
from tools.fyers.frames import write_frames
from tools.fyers.ist import day_start
from tools.fyers.kept import kept_index
from tools.fyers.ladder import STEPS
from tools.fyers.moved import named_for
from tools.fyers.rawstore import Raw

MONDAY, WEDNESDAY, THURSDAY, FRIDAY = (date(2026, 9, d) for d in (21, 23, 24, 25))
TUESDAY, OCTOBER = date(2026, 9, 29), date(2026, 10, 1)
LISTED = date(2026, 6, 25)
STRIKES = {THURSDAY: (75_000, 76_000), FRIDAY: (74_000,), TUESDAY: (75_500, 75_600)}
LAST = f"its contracts are those of {THURSDAY} by the days they traded"
EVERY = [74_000, 75_000, 75_500, 75_600, 76_000, 77_000]


def month(strike, side="CE"):
    return f"BSE:SENSEX26SEP{strike}{side}"


def world(out, trading=(MONDAY, WEDNESDAY, THURSDAY), strikes=STRIKES, until=None):
    raw = Raw(out, Plain())
    keep_spots(raw, (MONDAY, WEDNESDAY, THURSDAY, TUESDAY), price=75_510.0)
    keep_expiries(raw, SENSEX, [THURSDAY, FRIDAY, TUESDAY, OCTOBER])
    latest = max(strikes)
    for expiry, some in strikes.items():
        window = (LISTED, until or expiry if expiry == latest else expiry)
        for strike in some:
            for side in ("CE", "PE"):
                symbol = month(strike, side)
                keep_option(raw, symbol, expiry, trading, window=window)
    quiet = month(77_000)
    keep_option(raw, quiet, THURSDAY, (MONDAY,), window=(LISTED, THURSDAY))
    weekly = "BSE:SENSEX26O0175000CE"
    keep_option(raw, weekly, OCTOBER, (THURSDAY, TUESDAY), window=(LISTED, OCTOBER))
    return raw


def frames(out, first=MONDAY, last=TUESDAY):
    said = []
    raw = Raw(out, Plain())
    args = (raw, out, MASTERS, (1,), STEPS[0], first, last, Plain(), said.append)
    write_frames(*args)
    return said


def chain(out, day):
    header, held = read_chain_day(out, "BSE", "SENSEX", day)
    return header.expiry_date, [strike // 100 for strike in held[0].strikes]


def named(raw, underlying=SENSEX, window=(MONDAY, OCTOBER)):
    return named_for(raw, underlying, kept_index(raw, STEPS[0]), window)


def settled(raw, *more):
    return named(raw, *more).traded


def test_a_months_contracts_under_several_dates_are_those_of_the_day_they_last_traded(
    tmp_path,
):
    world(tmp_path)
    said = frames(tmp_path)
    for day in (MONDAY, WEDNESDAY, THURSDAY):
        assert chain(tmp_path, day) == (f"{THURSDAY}", EVERY)
    assert chain(tmp_path, TUESDAY) == (f"{OCTOBER}", [75_000])
    assert [line for line in said if "no expiry:" in line] == [
        f"1MIN CHAIN BSE SENSEX: {day} is no expiry: {LAST}"
        for day in (FRIDAY, TUESDAY)
    ]


@pytest.mark.parametrize("last", [TUESDAY, date(2026, 9, 28)], ids=["on it", "before"])
def test_the_date_is_the_next_one_when_they_traded_past_the_earlier(tmp_path, last):
    raw = world(tmp_path, trading=(MONDAY, THURSDAY, last))
    assert settled(raw) == {"BSE:SENSEX26SEP": TUESDAY}


def test_a_contract_under_both_dates_is_one_and_each_minute_counts_once(tmp_path):
    raw = world(tmp_path, strikes={THURSDAY: (75_000,), TUESDAY: (75_000,)})
    assert settled(raw) == {"BSE:SENSEX26SEP": THURSDAY}
    frames(tmp_path)
    fno(tmp_path, SENSEX)
    header, held = read_chain_day(tmp_path, "BSE", "SENSEX", MONDAY)
    at = held[0].strikes.index(7_500_000)
    assert header.expiry_date == f"{THURSDAY}"
    assert len(held) == 2 and held[0].calls.volume[at] == 75
    wide, minutes = read_day(tmp_path, MONDAY, "BSE/SENSEX")
    names = [i.symbol for i in wide.instruments]
    assert len(names) == len(set(names)) and len(minutes) == 2
    assert minutes[0].volume[names.index(month(75_000))] == 75


def test_a_date_whose_contracts_never_traded_settles_nothing_and_stays(tmp_path):
    raw = world(tmp_path, strikes={THURSDAY: (75_000,)})
    keep_option(raw, month(75_000), FRIDAY, (), window=(LISTED, FRIDAY))
    keep_option(raw, month(90_000), FRIDAY, (), window=(LISTED, FRIDAY))
    assert settled(raw) == {}
    assert not [line for line in frames(tmp_path) if "no expiry:" in line]


def test_the_wide_file_holds_them_all_under_it(tmp_path):
    world(tmp_path)
    fno(tmp_path, SENSEX)
    header, _ = read_day(tmp_path, MONDAY, "BSE/SENSEX")
    held = {i.strike_paise // 100: i.expiry for i in header.instruments}
    assert held == {strike: f"{THURSDAY}" for strike in EVERY}


@pytest.mark.parametrize(
    "world_of",
    [
        {"trading": (MONDAY, WEDNESDAY)},
        {"until": FRIDAY},
        {"strikes": {THURSDAY: STRIKES[THURSDAY]}},
    ],
    ids=[
        "they last traded before the first of the dates",
        "the latest date was not reached when they were asked",
        "all are under one date",
    ],
)
def test_otherwise_each_stays_under_its_own(tmp_path, world_of):
    assert settled(world(tmp_path, **world_of)) == {}


def test_a_symbol_masters_word_comes_first(tmp_path):
    raw = world(tmp_path)
    keep_masters(raw, [master_row(month(74_000), FRIDAY)])
    assert settled(raw) == {}
    assert named(raw).expiry(month(75_000)) == FRIDAY


def test_a_commodity_keeps_its_own_rule(tmp_path):
    raw = Raw(tmp_path, Plain())
    for expiry in (THURSDAY, TUESDAY):
        symbol = f"MCX:CRUDEOIL26SEP{expiry.day}00CE"
        window = (LISTED, expiry)
        keep_option(raw, symbol, expiry, (MONDAY, THURSDAY), CRUDE, window=window)
    assert settled(raw, CRUDE) == {}
    fno(tmp_path, CRUDE)
    header, _ = read_day(tmp_path, MONDAY, "MCX/CRUDEOIL")
    assert {i.expiry for i in header.instruments} == {f"{THURSDAY}", f"{TUESDAY}"}


def test_only_the_newest_answers_are_read(tmp_path):
    old = (date(2026, 3, 1), date(2026, 6, 24))
    raw = world(tmp_path)
    keep_option(raw, month(75_000), THURSDAY, (date(2026, 5, 4),), window=old)
    counted = Counted(tmp_path)
    assert settled(counted) == {"BSE:SENSEX26SEP": THURSDAY}
    answers = [name for name in counted.read if name.startswith("1MIN/")]
    assert answers and not [name for name in answers if f"{day_start(old[0])}" in name]


def test_a_range_none_of_its_answers_meets_reads_nothing_of_the_month(tmp_path):
    world(tmp_path)
    counted = Counted(tmp_path)
    assert settled(counted, SENSEX, (date(2026, 9, 30), OCTOBER)) == {}
    assert not [name for name in counted.read if "26SEP" in name]


def test_a_wide_record_is_current_whichever_days_of_the_year_are_asked(tmp_path):
    world(tmp_path)
    assert fno(tmp_path, SENSEX)[0].written == 4
    later = Range(OCTOBER, date(2026, 10, 2))
    outcome, said, _ = fno(tmp_path, SENSEX, window=later)
    assert outcome.written == 0
    assert any("day files were up to date" in line for line in said)


def test_a_month_the_range_meets_is_settled_by_its_answers_after_the_range(tmp_path):
    raw = world(tmp_path, trading=(MONDAY,))
    after = (WEDNESDAY, THURSDAY)
    keep_option(raw, month(76_500), THURSDAY, (THURSDAY,), window=after)
    assert settled(raw, SENSEX, (MONDAY, MONDAY)) == {"BSE:SENSEX26SEP": THURSDAY}
