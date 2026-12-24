from datetime import date

import pytest
from fyers_chains import DAY, NIFTY, Plain, keep_expiries
from fyers_fno import BANK, FRI, MON, bank, fno, future, path_of, read_day
from fyers_wide import MASTERS
from fyers_world import at
from test_fyers_fno_again import older_file, row
from tools.fyers.candles import decode
from tools.fyers.frames import write_frames
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw

DEC = date(2026, 12, 29)
ROLLS = (date(2026, 9, 29), date(2026, 10, 27), date(2026, 11, 24))
OCT = date(2026, 10, 15)
LIVE = (date(2026, 8, 25), date(2026, 12, 2))
WHOLE = (date(2026, 9, 21), DEC)
FUTURE = "NSE:NIFTY26DECFUT"
COPIED, OWN, LATE = 4000.0, 4100.0, 5000.0


def keep_live(raw, stamps, price, window=LIVE):
    more = {"endpoint": "history-oi", "price": price, "underlying": NIFTY}
    future(raw, DEC, FUTURE, stamps, window, **more)


def keep_whole(raw, stamps, price, window=WHOLE):
    future(raw, DEC, FUTURE, stamps, window, NIFTY, price=price)


def futures_only(out, day):
    raw = Raw(out, Plain())
    args = (MASTERS, (1,), STEPS[0], day, day, Plain(), lambda line: None)
    write_frames(raw, out, *args, futures_only=True)
    path = out / f"1MIN/FUTURES/NSE/NIFTY/2026/{day}.bin"
    if not path.exists():
        return None
    _, frames = decode(path.read_bytes(), Plain())
    return [(frame.timestamp_unix_ms // 1000, frame.close[0]) for frame in frames]


@pytest.fixture
def raw(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_expiries(raw, NIFTY, [], ROLLS)
    return raw


def test_an_expired_futures_own_answer_takes_the_place_of_the_copied_candles(
    raw, tmp_path
):
    keep_live(raw, [at(OCT, 9, 15), at(OCT, 9, 16)], COPIED)
    keep_whole(raw, [at(OCT, 9, 15), at(OCT, 9, 20)], OWN)
    assert futures_only(tmp_path, OCT) == [
        (at(OCT, 9, 15), 410_000),
        (at(OCT, 9, 20), 410_100),
    ]


def test_a_day_the_contract_itself_did_not_trade_has_no_futures_file(raw, tmp_path):
    keep_live(raw, [at(OCT, 9, 15)], COPIED)
    keep_whole(raw, [at(DAY, 9, 15)], OWN)
    assert futures_only(tmp_path, OCT) is None


def test_after_the_last_roll_a_day_is_the_expired_answers_alone_or_the_live_ones(
    raw, tmp_path
):
    keep_live(raw, [at(DAY, 9, 15), at(DAY, 9, 16), at(FRI, 9, 15)], LATE)
    keep_whole(raw, [at(DAY, 9, 16), at(DAY, 9, 17)], OWN)
    assert futures_only(tmp_path, DAY) == [
        (at(DAY, 9, 16), 410_000),
        (at(DAY, 9, 17), 410_100),
    ]
    assert futures_only(tmp_path, FRI) == [(at(FRI, 9, 15), 500_200)]


def test_a_live_futures_copied_candles_are_left_out_before_it_has_expired(
    raw, tmp_path
):
    keep_live(raw, [at(OCT, 9, 15), at(DAY, 9, 15)], COPIED)
    assert futures_only(tmp_path, OCT) is None
    assert futures_only(tmp_path, DAY) == [(at(DAY, 9, 15), 400_100)]


def test_what_was_asked_after_a_later_expiry_is_read_from_that_one(raw, tmp_path):
    january, symbol = date(2027, 1, 25), "NSE:NIFTY27JANFUT"
    more = {"endpoint": "history-oi", "underlying": NIFTY}
    keep_expiries(raw, NIFTY, [], (*ROLLS, DEC))
    held, asked_late = date(2026, 12, 24), date(2026, 12, 28)
    first, second = (date(2026, 8, 25), held), (date(2026, 12, 25), date(2026, 12, 30))
    future(raw, january, symbol, [at(held, 9, 15)], first, **more)
    late = [at(asked_late, 9, 15), at(second[1], 9, 15)]
    future(raw, january, symbol, late, second, **more)
    assert futures_only(tmp_path, held) == [(at(held, 9, 15), 500_000)]
    assert futures_only(tmp_path, asked_late) is None
    assert futures_only(tmp_path, second[1]) == [(late[1], 500_100)]


def wide_future(out, day, symbol):
    header, frames = read_day(out, day)
    row = [item.symbol for item in header.instruments].index(symbol)
    traded = [frame for frame in frames if frame.flags[row]]
    return [(f.timestamp_unix_ms // 1000, f.close[row]) for f in traded]


@pytest.mark.parametrize("day", [MON, FRI])
def test_a_wide_file_takes_the_expired_answer_over_what_an_older_file_held(
    tmp_path, day
):
    raw = bank(tmp_path)
    live, window = "NSE:BANKNIFTY26DECFUT", (date(2026, 9, 1), date(2026, 12, 2))
    stamps = [at(day, 9, 15), at(day, 9, 16)]
    more = {"endpoint": "history-oi", "price": COPIED}
    future(raw, DEC, live, stamps, window, **more)
    held = [row(stamp, COPIED + n) for n, stamp in enumerate(stamps)]
    older_file(tmp_path, day, {live: held})
    future(raw, DEC, live, [stamps[0], at(day, 9, 20)], WHOLE, price=OWN)
    fno(tmp_path, only=BANK)
    assert wide_future(tmp_path, day, live) == [
        (stamps[0], 410_000),
        (at(day, 9, 20), 410_100),
    ]


def test_a_wide_file_keeps_the_live_answer_of_a_day_the_expired_one_lacks(tmp_path):
    raw = bank(tmp_path)
    live, window = "NSE:BANKNIFTY26DECFUT", (date(2026, 9, 1), date(2026, 12, 2))
    more = {"endpoint": "history-oi", "price": LATE}
    future(raw, DEC, live, [at(FRI, 9, 15)], window, **more)
    future(raw, DEC, live, [at(date(2026, 11, 30), 9, 15)], WHOLE, price=OWN)
    fno(tmp_path, only=BANK)
    assert wide_future(tmp_path, FRI, live) == [(at(FRI, 9, 15), 500_000)]


def test_an_older_wide_file_still_may_not_lose_a_day_the_expired_answer_lacks(
    tmp_path,
):
    raw = bank(tmp_path)
    live, window = "NSE:BANKNIFTY26DECFUT", (date(2026, 9, 1), date(2026, 12, 2))
    more = {"endpoint": "history-oi", "price": COPIED}
    future(raw, DEC, live, [at(FRI, 9, 15)], window, **more)
    held = [row(at(FRI, 9, 15), COPIED), row(at(FRI, 9, 16), COPIED)]
    before = older_file(tmp_path, FRI, {live: held})
    late = date(2026, 12, 3)
    future(raw, DEC, live, [at(late, 9, 15)], (late, DEC), price=OWN)
    _, said, _ = fno(tmp_path, only=BANK)
    assert path_of(tmp_path, FRI).read_bytes() == before
    assert any(f"{live} at 09:16" in line for line in said)
