import json
from datetime import date

import pytest
from fyers_chains import (
    DAY,
    EARLIER,
    NEAR,
    NIFTY,
    SENSEX,
    VIX,
    Plain,
    keep_chain,
    keep_contract,
    keep_expiries,
    keep_index,
    option_row,
    option_symbol,
)
from fyers_wide import MASTERS
from fyers_world import at
from tools.fyers.candles import FLAG_PRESENT, FLAG_VOLUME
from tools.fyers.chainfile import Candle, decode_chain
from tools.fyers.expiries import write_expiries
from tools.fyers.frames import write_frames
from tools.fyers.groups import CHAIN, groups
from tools.fyers.kept import KeptPlaces
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw

FAR = date(2026, 12, 8)
LATER = date(2026, 12, 15)
NEXT = date(2026, 11, 27)
STRIKES = list(range(22_000, 28_000, 50))
SPOT = (25_040.0, 25_100.0, 26_000.0)
LIFE = (date(2026, 11, 2), DAY)


class Counted(Raw):
    def __init__(self, out):
        super().__init__(out, Plain())
        self.read = []

    def text(self, key):
        self.read.append(key)
        return super().text(key)


def group_of(name):
    found = groups(MASTERS, (1,))
    return next(g for g in found if g.segment == CHAIN and g.name == name)


def expiries(out, first=DAY, last=DAY, name="NIFTY", into=None, hold=None):
    said = []
    raw = Counted(out)
    group = group_of(name)
    index = [item for _, item in group.selected(KeptPlaces(raw, STEPS[0]))]
    args = (raw, into or out, group, index, STEPS[0], (first, last), Plain())
    limit = {} if hold is None else {"hold_bytes": hold}
    outcome = write_expiries(*args, said.append, **limit)
    return outcome, said, [key for key in raw.read if not key.startswith("lists/")]


def path_of(out, expiry, day=DAY, place="NSE/NIFTY"):
    return out / f"1MIN/EXPIRY/{place}/{day:%Y}/{day}/{expiry}.bin"


def read_day(out, expiry, day=DAY, place="NSE/NIFTY"):
    return decode_chain(path_of(out, expiry, day, place).read_bytes(), Plain())


def day_files(out):
    return {str(p.relative_to(out)) for p in (out / "1MIN").rglob("*.bin")}


def keep_spot(raw, day=DAY, spot=SPOT):
    keep_index(raw, NIFTY, day, {at(day, 9, 15 + n): p for n, p in enumerate(spot)})


def three_expiries(out):
    raw = Raw(out, Plain())
    keep_spot(raw)
    keep_index(raw, VIX, DAY, {at(DAY, 9, 15): 12.25})
    keep_chain(raw, NIFTY, "NIFTY", NEAR, STRIKES[50:60])
    keep_chain(raw, NIFTY, "NIFTY", FAR, STRIKES)
    keep_chain(raw, NIFTY, "NIFTY", LATER, STRIKES[40:80:10])
    keep_expiries(raw, NIFTY, [date(2026, 11, 24), NEAR, FAR, LATER])
    return raw


@pytest.fixture
def nifty(tmp_path):
    three_expiries(tmp_path)
    return tmp_path


def test_each_expiry_beyond_the_nearest_is_a_chain_file_of_its_own(nifty):
    outcome, _, _ = expiries(nifty)
    assert outcome.written == 2
    assert day_files(nifty) == {
        f"1MIN/EXPIRY/NSE/NIFTY/2026/{DAY}/{expiry}.bin" for expiry in (FAR, LATER)
    }
    header, frames = read_day(nifty, FAR)
    assert (header.trading_date, header.expiry_date, header.underlying) == (
        "2026-11-26",
        "2026-12-08",
        "NIFTY",
    )
    assert (header.spot_symbol, header.vix_symbol) == (NIFTY, VIX)
    assert header.atm_strike_paise == 2_505_000
    assert len(frames[0].strikes) == 101
    assert frames[0].spot.close == 2_504_000
    assert frames[0].vix == Candle(
        FLAG_PRESENT | FLAG_VOLUME, 1225, 1325, 1125, 1225, 0
    )
    later, held = read_day(nifty, LATER)
    assert (later.expiry_date, later.atm_strike_paise) == ("2026-12-15", 2_500_000)
    assert held[0].strikes == (2_400_000, 2_450_000, 2_500_000, 2_550_000)


def test_a_minute_without_a_candle_is_unknown_and_not_zero_traded(nifty):
    expiries(nifty)
    _, frames = read_day(nifty, FAR)
    assert len(frames) == 3
    assert all(frames[1].calls.flags) and all(frames[1].puts.flags)
    for side in (frames[2].calls, frames[2].puts):
        assert set(side.flags) == {0}


@pytest.mark.parametrize("name", ["NIFTY", "SENSEX"])
def test_its_bytes_are_those_frames_writes_where_the_expiry_is_the_nearest(
    tmp_path, name
):
    symbol, exchange = (NIFTY, "NSE") if name == "NIFTY" else (SENSEX, "BSE")
    alone, among = tmp_path / "alone", tmp_path / "among"
    for out in (alone, among):
        raw = Raw(out, Plain())
        keep_index(raw, symbol, DAY, {at(DAY, 9, 15): 25_040.0})
        keep_index(raw, VIX, DAY, {at(DAY, 9, 16): 12.25})
        keep_chain(raw, symbol, name, FAR, STRIKES)
    keep_chain(Raw(among, Plain()), symbol, name, NEAR, STRIKES[:20])
    write_frames(
        Raw(alone, Plain()),
        alone,
        MASTERS,
        (1,),
        STEPS[0],
        DAY,
        DAY,
        Plain(),
        lambda line: None,
    )
    expiries(among, name=name)
    nearest = alone / f"1MIN/CHAIN/{exchange}/{name}/2026/{DAY}.bin"
    written = path_of(among, FAR, place=f"{exchange}/{name}")
    assert written.read_bytes() == nearest.read_bytes()


def test_the_nearest_chain_and_every_other_day_file_stay_as_they_were(nifty):
    args = (MASTERS, (1,), STEPS[0], DAY, DAY, Plain(), lambda line: None)
    write_frames(Raw(nifty, Plain()), nifty, *args)
    before = {name: (nifty / name).read_bytes() for name in day_files(nifty)}
    assert f"1MIN/CHAIN/NSE/NIFTY/2026/{DAY}.bin" in before
    expiries(nifty)
    assert {name: (nifty / name).read_bytes() for name in before} == before
    assert day_files(nifty) - set(before) == {
        f"1MIN/EXPIRY/NSE/NIFTY/2026/{DAY}/{expiry}.bin" for expiry in (FAR, LATER)
    }


def keep_strike(raw, expiry, strike, windows):
    for side in ("CE", "PE"):
        symbol = option_symbol(NIFTY, "NIFTY", expiry, strike, side)
        for window, stamps in windows:
            rows = [option_row(stamp, strike // 100) for stamp in stamps]
            keep_contract(raw, NIFTY, expiry, symbol, window, rows)


def test_a_strike_first_trading_during_a_day_joins_the_axis_the_next_day(tmp_path):
    raw = Raw(tmp_path, Plain())
    for day in (DAY, NEXT):
        keep_spot(raw, day)
    keep_expiries(raw, NIFTY, [NEAR, FAR])
    keep_strike(raw, FAR, 25_000, [(LIFE, [at(EARLIER, 10, 0), at(DAY, 9, 16)])])
    keep_strike(raw, FAR, 25_050, [(LIFE, [at(DAY, 14, 0)])])
    october = (date(2026, 10, 1), date(2026, 10, 31))
    keep_strike(raw, FAR, 24_950, [(october, [at(date(2026, 10, 20), 10, 0)])])
    after = (NEXT, NEXT)
    for strike in (25_000, 25_050):
        keep_strike(raw, FAR, strike, [(after, [at(NEXT, 9, 17)])])
    expiries(tmp_path, DAY, NEXT)
    assert read_day(tmp_path, FAR, DAY)[1][0].strikes == (2_495_000, 2_500_000)
    assert read_day(tmp_path, FAR, NEXT)[1][0].strikes == (
        2_495_000,
        2_500_000,
        2_505_000,
    )


def test_an_expiry_whose_strikes_all_begin_after_the_first_spot_candle_is_named(
    tmp_path,
):
    raw = Raw(tmp_path, Plain())
    keep_spot(raw)
    keep_expiries(raw, NIFTY, [NEAR, FAR])
    keep_strike(raw, FAR, 25_000, [(LIFE, [at(DAY, 11, 0)])])
    outcome, said, _ = expiries(tmp_path)
    assert outcome.written == 0 and day_files(tmp_path) == set()
    line = (
        "1MIN EXPIRY NSE NIFTY: not written, no strike of the expiry had a candle"
        " by the first spot candle: 2026-12-08 (1 day, 2026-11-26)"
    )
    assert [text for text in said if "not written" in text] == [line]


def test_what_cannot_be_written_is_named_once_for_each_reason(tmp_path):
    raw = Raw(tmp_path, Plain())
    for day in (EARLIER, DAY):
        keep_spot(raw, day)
    days = (EARLIER, date(2026, 11, 24), date(2026, 11, 25), DAY)
    keep_chain(raw, NIFTY, "NIFTY", NEAR, [25_000], days)
    keep_chain(raw, NIFTY, "NIFTY", FAR, [25_000], days)
    keep_chain(raw, NIFTY, "NIFTY", LATER, [25_000], (EARLIER,))
    quiet, unkept = date(2026, 12, 22), date(2026, 12, 29)
    keep_strike(raw, quiet, 25_000, [(LIFE, [])])
    keep_expiries(raw, NIFTY, [NEAR, FAR, LATER, quiet, unkept])
    outcome, said, _ = expiries(tmp_path, EARLIER, DAY)
    assert outcome.written == 3
    named = "1MIN EXPIRY NSE NIFTY: not written, "
    assert sorted(line for line in said if "not written" in line) == [
        named + "no option answer of it is kept: 2026-12-29",
        named
        + "no spot candle, so no ATM: 2026-12-08 (2 days, 2026-11-24 to 2026-11-25)",
        named
        + "no strike of its axis has a candle that day: 2026-12-15 (1 day, 2026-11-26)",
        named + "none of its kept answers holds a candle: 2026-12-22",
    ]


def test_each_answer_is_read_once_and_only_those_a_file_needs(tmp_path):
    three_expiries(tmp_path)
    raw = Raw(tmp_path, Plain())
    wednesday = date(2026, 11, 25)
    keep_spot(raw, wednesday)
    keep_strike(raw, FAR, 29_000, [(LIFE, [])])
    keep_strike(raw, FAR, 25_050, [((date(2026, 12, 2), FAR), [at(FAR, 10, 0)])])
    _, _, read = expiries(tmp_path, wednesday, DAY)
    assert len(read) == len(set(read))
    options = [key for key in read if key.startswith("1MIN/expired-greeks/")]
    assert {key.split("/")[3] for key in options} == {str(FAR), str(LATER)}
    assert len(options) == 2 * len(STRIKES) + 2 * len(STRIKES[40:80:10])


def test_an_answer_with_greeks_again_is_preferred_and_read_once(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_spot(raw)
    keep_expiries(raw, NIFTY, [NEAR, FAR])
    symbols = [option_symbol(NIFTY, "NIFTY", FAR, s, "CE") for s in (25_000, 25_050)]
    stamp = at(DAY, 9, 15)
    plain = option_row(stamp, 250.0)[:7]
    for symbol in symbols:
        keep_contract(raw, NIFTY, FAR, symbol, LIFE, [plain], "expired")
    again = [option_row(stamp, 251.0)]
    keep_contract(raw, NIFTY, FAR, symbols[0], LIFE, again, "expired-greeks-again")
    keep_contract(raw, NIFTY, FAR, symbols[1], LIFE, [plain], "expired-greeks-again")
    _, _, read = expiries(tmp_path)
    calls = read_day(tmp_path, FAR)[1][0].calls
    assert (calls.close, calls.iv) == ((25_100, 25_000), (17.84, 0.0))
    assert len(read) == len(set(read))


def test_a_second_run_reads_no_answer_and_writes_nothing(nifty):
    expiries(nifty)
    before = {p: p.stat().st_mtime_ns for p in (nifty / "1MIN").rglob("*.bin")}
    outcome, said, read = expiries(nifty)
    assert (outcome.written, outcome.kept, read) == (0, 2, [])
    assert {p: p.stat().st_mtime_ns for p in before} == before
    assert said[-1] == (
        "1MIN EXPIRY NSE NIFTY: 0 day files written for 0 expiries from 0 answers;"
        " 2 files of 2 expiries were up to date"
    )


def test_a_restart_names_again_what_an_expiry_kept_as_it_was_could_not_write(tmp_path):
    raw = three_expiries(tmp_path)
    keep_spot(raw, NEXT)
    _, first, _ = expiries(tmp_path, DAY, NEXT)
    _, again, read = expiries(tmp_path, DAY, NEXT)
    missed = [line for line in first if "not written" in line]
    assert len(missed) == 1 and read == []
    assert [line for line in again if "not written" in line] == missed


def test_only_an_expiry_with_a_new_answer_or_a_missing_file_is_written_again(nifty):
    expiries(nifty)
    raw = Raw(nifty, Plain())
    symbol = option_symbol(NIFTY, "NIFTY", LATER, 25_000, "CE")
    rows = [option_row(at(DAY, 9, 17), 252.0)]
    keep_contract(raw, NIFTY, LATER, symbol, (DAY, DAY), rows)
    outcome, _, read = expiries(nifty)
    assert (outcome.written, outcome.kept) == (1, 1)
    assert not [key for key in read if f"/{FAR}/" in key]
    calls = read_day(nifty, LATER)[1][2].calls
    assert calls.close == (0, 0, 25_200, 0)
    path_of(nifty, FAR).unlink()
    outcome, _, _ = expiries(nifty)
    assert (outcome.written, outcome.kept) == (1, 1)
    assert path_of(nifty, FAR).is_file()


def test_a_wider_range_is_written_and_a_narrower_one_is_up_to_date(nifty):
    keep_spot(Raw(nifty, Plain()), EARLIER)
    expiries(nifty)
    outcome, _, _ = expiries(nifty, EARLIER, DAY)
    assert outcome.written == 5
    assert path_of(nifty, NEAR, EARLIER).is_file()
    outcome, _, read = expiries(nifty, EARLIER, EARLIER)
    assert (outcome.written, outcome.kept, read) == (0, 3, [])


def test_another_folder_takes_the_files_and_the_raw_root_nothing(nifty, tmp_path):
    into = tmp_path / "trial"
    before = {p for p in nifty.rglob("*") if into not in p.parents and p != into}
    expiries(nifty, into=into)
    after = {p for p in nifty.rglob("*") if into not in p.parents and p != into}
    assert after == before
    assert path_of(into, FAR).is_file()


def test_rows_past_the_memory_limit_pass_through_the_disk_and_give_the_same_files(
    nifty, tmp_path
):
    small, large = tmp_path / "small", tmp_path / "large"
    expiries(nifty, into=small, hold=1)
    expiries(nifty, into=large)
    assert len(day_files(small)) == 2 and day_files(small) == day_files(large)
    for name in day_files(small):
        assert (small / name).read_bytes() == (large / name).read_bytes()
    assert not list((small / "_state").rglob("*.rows"))


def test_an_unreadable_answer_is_refused_with_a_message_and_the_rest_written(nifty):
    raw = Raw(nifty, Plain())
    key = next(e["key"] for e in raw.entries() if f"/{LATER}/" in e["key"])
    raw.keep(key, json.dumps({"s": "ok", "candles": [[1, 2]]}), "ok", 1)
    outcome, said, _ = expiries(nifty)
    assert outcome.written == 2
    assert any(line.startswith(f"refused {key}") for line in said)


def test_an_answer_whose_file_is_gone_is_named(nifty):
    raw = Raw(nifty, Plain())
    entry = next(e for e in raw.entries() if f"/{LATER}/" in e["key"])
    (nifty / "_raw" / entry["file"]).unlink()
    outcome, said, _ = expiries(nifty)
    assert outcome.written == 2
    line = (
        f"missing {entry['key']}: its file is not in _raw; no candle of it is written"
    )
    assert [text for text in said if text.startswith("missing")] == [line]
