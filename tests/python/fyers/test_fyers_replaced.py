from datetime import date

import pytest
from fyers_chains import Plain, keep_expiries, read_chain_day
from fyers_fno import BANK
from fyers_moved import keep_option, keep_spots, raw_files
from fyers_wide import MASTERS

from tools.fyers.frames import write_frames
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw

TUESDAY, WEDNESDAY, THURSDAY, FRIDAY = (date(2023, 9, d) for d in (5, 6, 7, 8))
FOLLOWING, AFTER = date(2023, 9, 13), date(2023, 9, 14)
DAYS = (TUESDAY, WEDNESDAY, THURSDAY, FRIDAY)
CODE = {WEDNESDAY: "23906", THURSDAY: "23907", FOLLOWING: "23913", AFTER: "23914"}
LISTED = date(2023, 8, 1)
OLD_NAMES = (date(2023, 8, 31),)
GONE = (
    f"1MIN CHAIN NSE BANKNIFTY: {THURSDAY} is no expiry: none of its options has a "
    f"candle that day, those of {FOLLOWING} have"
)


def contract(expiry, strike=44_000, side="CE"):
    return f"NSE:BANKNIFTY{CODE[expiry]}{strike}{side}"


def world(out, traded, listed=(WEDNESDAY, THURSDAY, FOLLOWING, AFTER)):
    raw = Raw(out, Plain())
    keep_spots(raw, DAYS, BANK, 44_010.0)
    keep_expiries(raw, BANK, list(listed))
    for expiry, trading in traded.items():
        for side in ("CE", "PE"):
            symbol, window = contract(expiry, side=side), (LISTED, expiry)
            keep_option(raw, symbol, expiry, trading, BANK, window=window)
    return raw


def frames(out, first=TUESDAY, last=FRIDAY, numbers=(2,), **options):
    said = []
    raw = Raw(out, Plain())
    args = (raw, out, MASTERS, numbers, STEPS[0], first, last, Plain(), said.append)
    write_frames(*args, **options)
    return said


def expiries(out):
    folder = out / "1MIN/CHAIN/NSE/BANKNIFTY/2023"
    days = [date.fromisoformat(p.stem) for p in sorted(folder.glob("*.bin"))]
    read = (read_chain_day(out, "NSE", "BANKNIFTY", day) for day in days)
    return {
        day: header.expiry_date for day, (header, _) in zip(days, read, strict=True)
    }


def test_a_date_its_week_replaced_gives_its_day_to_the_next_expiry(tmp_path):
    traded = {
        WEDNESDAY: DAYS[:2],
        THURSDAY: OLD_NAMES,
        FOLLOWING: DAYS,
        AFTER: OLD_NAMES,
    }
    world(tmp_path, traded)
    before = raw_files(tmp_path)
    said = frames(tmp_path)
    assert expiries(tmp_path) == {
        TUESDAY: f"{WEDNESDAY}",
        WEDNESDAY: f"{WEDNESDAY}",
        THURSDAY: f"{FOLLOWING}",
        FRIDAY: f"{FOLLOWING}",
    }
    assert [line for line in said if "no expiry:" in line] == [GONE]
    assert raw_files(tmp_path) == before


def test_the_day_alone_is_written_the_same(tmp_path):
    traded = {WEDNESDAY: DAYS[:2], THURSDAY: OLD_NAMES, FOLLOWING: DAYS}
    world(tmp_path, traded)
    assert GONE in frames(tmp_path, THURSDAY, THURSDAY)
    assert expiries(tmp_path) == {THURSDAY: f"{FOLLOWING}"}
    assert GONE not in frames(tmp_path, FRIDAY, FRIDAY)


@pytest.mark.parametrize(
    ("traded", "listed"),
    [
        (
            {WEDNESDAY: DAYS[:2], THURSDAY: DAYS[:3], FOLLOWING: DAYS},
            (WEDNESDAY, THURSDAY, FOLLOWING),
        ),
        (
            {WEDNESDAY: DAYS[:2], THURSDAY: DAYS[:2], FOLLOWING: OLD_NAMES},
            (WEDNESDAY, THURSDAY, FOLLOWING),
        ),
        ({THURSDAY: DAYS[:2], FOLLOWING: DAYS}, (THURSDAY, FOLLOWING)),
    ],
    ids=[
        "one of its options has a candle that day",
        "no option of the next has one either",
        "it is the only expiry of its week",
    ],
)
def test_any_other_date_stays_an_expiry(tmp_path, traded, listed):
    world(tmp_path, traded, listed)
    said = frames(tmp_path)
    assert expiries(tmp_path)[THURSDAY] == f"{THURSDAY}"
    assert not [line for line in said if "no expiry:" in line]


def test_one_whose_options_are_not_kept_is_unknown_and_gets_no_chain(tmp_path):
    world(tmp_path, {WEDNESDAY: DAYS[:2], FOLLOWING: DAYS})
    said = frames(tmp_path)
    assert THURSDAY not in expiries(tmp_path)
    assert not [line for line in said if "no expiry:" in line]


def test_nothing_is_read_for_a_date_outside_the_range(tmp_path):
    traded = {WEDNESDAY: DAYS[:2], THURSDAY: OLD_NAMES, FOLLOWING: DAYS}
    world(tmp_path, traded)
    for path in (tmp_path / "_raw/1MIN").rglob("*23907*/*"):
        path.write_text("[")
    assert not [s for s in frames(tmp_path, TUESDAY, WEDNESDAY) if "refused" in s]
