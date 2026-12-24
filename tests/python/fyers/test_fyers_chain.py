from datetime import date

import pytest
from fyers_chains import (
    DAY,
    EARLIER,
    GREEKS,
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
    read_chain_day,
)
from fyers_wide import MASTERS
from fyers_world import at
from tools.fyers.candles import (
    FLAG_DELTA,
    FLAG_GAMMA,
    FLAG_IV,
    FLAG_OI,
    FLAG_PRESENT,
    FLAG_THETA,
    FLAG_VEGA,
    FLAG_VOLUME,
    decode,
)
from tools.fyers.chainfile import Candle
from tools.fyers.frames import write_frames
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw

STRIKES = list(range(22_000, 28_000, 50))
NEXT = date(2026, 11, 27)
EVERY = FLAG_PRESENT | FLAG_VOLUME | FLAG_OI | FLAG_IV | FLAG_DELTA
EVERY |= FLAG_GAMMA | FLAG_THETA | FLAG_VEGA
NOTHING = Candle(0, 0, 0, 0, 0, 0)
MONTHLY = (date(2026, 10, 27), date(2026, 11, 24), date(2026, 12, 29))


def run(out, first=DAY, last=DAY):
    said = []
    raw = Raw(out, Plain())
    args = (MASTERS, (1,), STEPS[0], first, last, Plain(), said.append)
    return write_frames(raw, out, *args), said


def nifty_day(out, spot):
    raw = Raw(out, Plain())
    keep_index(raw, NIFTY, DAY, {at(DAY, 9, 15 + n): p for n, p in enumerate(spot)})
    keep_chain(raw, NIFTY, "NIFTY", NEAR, STRIKES)
    keep_chain(raw, NIFTY, "NIFTY", date(2026, 12, 8), STRIKES[50:60])
    keep_chain(raw, NIFTY, "NIFTY", date(2026, 11, 24), STRIKES[50:60], (EARLIER,))
    options = [date(2026, 11, 24), NEAR, date(2026, 12, 8)]
    keep_expiries(raw, NIFTY, options, MONTHLY)
    return raw


@pytest.fixture
def nifty(tmp_path):
    nifty_day(tmp_path, (25_040.0, 25_100.0, 26_000.0))
    return tmp_path


def paise_axis(first, last):
    return tuple(s * 100 for s in range(first, last + 1, 50))


def test_a_nifty_day_is_one_chain_of_its_nearest_expiry_fixed_at_its_first_spot(
    nifty,
):
    run(nifty)
    header, frames = read_chain_day(nifty, "NSE", "NIFTY", DAY)
    assert (
        header.timeframe,
        header.trading_date,
        header.exchange,
        header.underlying,
        header.expiry_date,
        header.source,
        header.spot_symbol,
        header.vix_symbol,
        header.atm_strike_paise,
    ) == (
        "1MIN",
        "2026-11-26",
        "NSE",
        "NIFTY",
        "2026-12-01",
        "fyers",
        NIFTY,
        VIX,
        2_505_000,
    )
    axis = paise_axis(22_550, 27_550)
    assert len(axis) == 101
    assert all(frame.strikes == axis for frame in frames)
    assert [f.timestamp_unix_ms for f in frames] == [
        at(DAY, 9, 15 + n) * 1000 for n in range(3)
    ]
    assert [f.sequence for f in frames] == [0, 1, 2]
    first = frames[0]
    assert first.spot == Candle(
        FLAG_PRESENT | FLAG_VOLUME, 2_504_000, 2_504_100, 2_503_900, 2_504_000, 0
    )
    i = axis.index(2_505_000)
    calls, puts = first.calls, first.puts
    assert (calls.flags[i], calls.open[i], calls.high[i], calls.low[i]) == (
        EVERY,
        25_100,
        25_200,
        25_000,
    )
    assert (calls.close[i], calls.volume[i], calls.oi[i]) == (25_100, 75, 1500)
    assert [
        side[i]
        for side in (calls.iv, calls.delta, calls.gamma, calls.theta, calls.vega)
    ] == GREEKS
    assert (puts.flags[i], puts.close[i]) == (EVERY, 25_200)
    assert frames[1].calls.close[i] == 25_200
    assert frames[2].spot.close == 2_600_000


def test_a_minute_without_a_value_carries_none_and_says_so(nifty):
    run(nifty)
    _, frames = read_chain_day(nifty, "NSE", "NIFTY", DAY)
    quiet = frames[2]
    for side in (quiet.calls, quiet.puts):
        assert set(side.flags) == {0}
        assert set(side.close) | set(side.oi) | set(side.iv) == {0}
    assert all(f.vix == NOTHING for f in frames)


@pytest.mark.parametrize(
    ("spot", "atm", "axis", "width"),
    [
        (22_510.0, 2_250_000, paise_axis(22_000, 25_000), 10 + 1 + 50),
        (27_900.0, 2_790_000, paise_axis(25_400, 27_950), 50 + 1 + 1),
    ],
)
def test_a_side_with_fewer_than_fifty_listed_strikes_keeps_only_the_listed_ones(
    tmp_path, spot, atm, axis, width
):
    nifty_day(tmp_path, (spot,))
    run(tmp_path)
    header, frames = read_chain_day(tmp_path, "NSE", "NIFTY", DAY)
    assert header.atm_strike_paise == atm
    assert len(axis) == width
    assert all(frame.strikes == axis for frame in frames)


def test_a_spot_halfway_between_two_strikes_takes_the_higher_as_tickvault_rounds(
    tmp_path,
):
    raw = Raw(tmp_path, Plain())
    keep_index(raw, NIFTY, DAY, {at(DAY, 9, 15): 25_025.0})
    keep_chain(raw, NIFTY, "NIFTY", NEAR, [25_000, 25_050])
    run(tmp_path)
    header, frames = read_chain_day(tmp_path, "NSE", "NIFTY", DAY)
    assert header.atm_strike_paise == 2_505_000
    assert frames[0].strikes == (2_500_000, 2_505_000)


def keep_strike(raw, strike, windows):
    for side in ("CE", "PE"):
        symbol = option_symbol(NIFTY, "NIFTY", NEAR, strike, side)
        for window, stamps in windows:
            rows = [option_row(stamp, strike // 100) for stamp in stamps]
            keep_contract(raw, NIFTY, NEAR, symbol, window, rows)


def test_a_strike_first_trading_during_a_day_joins_the_axis_the_next_day(tmp_path):
    raw = Raw(tmp_path, Plain())
    for day in (DAY, NEXT):
        keep_index(
            raw, NIFTY, day, {at(day, 9, 15): 25_000.0, at(day, 14, 0): 25_010.0}
        )
    keep_chain(raw, NIFTY, "NIFTY", NEAR, [25_000], (EARLIER, DAY, NEXT))
    life = (date(2026, 11, 2), NEAR)
    keep_strike(raw, 25_050, [(life, [at(DAY, 14, 0), at(NEXT, 9, 16)])])
    run(tmp_path, DAY, NEXT)
    _, today = read_chain_day(tmp_path, "NSE", "NIFTY", DAY)
    _, tomorrow = read_chain_day(tmp_path, "NSE", "NIFTY", NEXT)
    assert {f.strikes for f in today} == {(2_500_000,)}
    assert {f.strikes for f in tomorrow} == {(2_500_000, 2_505_000)}
    late = next(f for f in tomorrow if f.timestamp_unix_ms == at(NEXT, 9, 16) * 1000)
    assert late.calls.close[1] == 25_000


def test_a_strike_traded_in_the_first_spot_minute_or_an_earlier_window_is_on_it(
    tmp_path,
):
    raw = Raw(tmp_path, Plain())
    keep_index(raw, NIFTY, DAY, {at(DAY, 9, 15): 25_000.0})
    life = (date(2026, 11, 2), NEAR)
    keep_strike(raw, 25_000, [(life, [at(DAY, 9, 15)])])
    keep_strike(raw, 25_050, [(life, [at(DAY, 9, 16)])])
    october = (date(2026, 10, 1), date(2026, 10, 31))
    keep_strike(raw, 24_950, [(october, [at(date(2026, 10, 20), 10, 0)]), (life, [])])
    run(tmp_path)
    _, frames = read_chain_day(tmp_path, "NSE", "NIFTY", DAY)
    assert {f.strikes for f in frames} == {(2_495_000, 2_500_000)}
    assert frames[0].calls.flags == (0, EVERY)


def test_the_vix_candle_rides_in_each_frame_it_has_one_for(nifty):
    keep_index(Raw(nifty, Plain()), VIX, DAY, {at(DAY, 9, 15): 12.25})
    run(nifty)
    _, frames = read_chain_day(nifty, "NSE", "NIFTY", DAY)
    assert frames[0].vix == Candle(
        FLAG_PRESENT | FLAG_VOLUME, 1225, 1325, 1125, 1225, 0
    )
    assert frames[1].vix == NOTHING


def test_a_live_future_that_is_not_its_months_last_expiry_is_not_written(nifty):
    raw = Raw(nifty, Plain())
    weekly = date(2026, 12, 15)
    row = [at(DAY, 9, 15), 25_100.0, 25_110.0, 25_090.0, 25_105.0, 900, 12_000]
    keep_contract(
        raw,
        NIFTY,
        weekly,
        "NSE:NIFTY26D15FUT",
        (date(2026, 11, 2), DAY),
        [row],
        "history-oi",
    )
    _, said = run(nifty)
    assert not (nifty / "1MIN/FUTURES").exists()
    assert any("NSE:NIFTY26D15FUT" in line and "month's last" in line for line in said)


def test_futures_go_to_a_day_file_of_their_own_and_no_fno_file_is_written(nifty):
    raw = Raw(nifty, Plain())
    december, january = date(2026, 12, 29), date(2027, 1, 26)
    keep_contract(
        raw,
        NIFTY,
        december,
        "NSE:NIFTY26DECFUT",
        (date(2026, 11, 2), december),
        [[at(DAY, 9, 15), 25_100.0, 25_110.0, 25_090.0, 25_105.0, 900, 12_000]],
        "expired",
    )
    keep_contract(
        raw,
        NIFTY,
        january,
        "NSE:NIFTY27JANFUT",
        (date(2026, 11, 2), date(2026, 12, 2)),
        [[at(DAY, 9, 16), 25_200.0, 25_210.0, 25_190.0, 25_205.0, 30, 400]],
        "history-oi",
    )
    run(nifty)
    path = nifty / "1MIN/FUTURES/NSE/NIFTY/2026/2026-11-26.bin"
    header, frames = decode(path.read_bytes(), Plain())
    assert (header.segment, header.exchange, header.name, header.schema_version) == (
        "FUTURES",
        "NSE",
        "NIFTY",
        2,
    )
    assert [(i.symbol, i.kind, i.expiry) for i in header.instruments] == [
        ("NSE:NIFTY26DECFUT", "future", "2026-12-29"),
        ("NSE:NIFTY27JANFUT", "future", "2027-01-26"),
    ]
    assert [f.timestamp_unix_ms for f in frames] == [
        at(DAY, 9, 15) * 1000,
        at(DAY, 9, 16) * 1000,
    ]
    assert (frames[0].close, frames[0].oi, frames[0].flags[1]) == (
        (2_510_500, 0),
        (12_000, 0),
        0,
    )
    assert (nifty / "1MIN/INDEX/NSE/NIFTY/2026/2026-11-26.bin").is_file()
    assert not (nifty / "1MIN/FNO").exists()


def test_sensex_is_a_chain_of_its_own_with_india_vix(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_index(raw, SENSEX, DAY, {at(DAY, 9, 15): 81_020.0})
    keep_index(raw, VIX, DAY, {at(DAY, 9, 15): 12.25})
    keep_chain(raw, SENSEX, "SENSEX", date(2026, 12, 3), [80_900, 81_000, 81_100])
    run(tmp_path)
    header, frames = read_chain_day(tmp_path, "BSE", "SENSEX", DAY)
    assert (header.exchange, header.underlying, header.expiry_date) == (
        "BSE",
        "SENSEX",
        "2026-12-03",
    )
    assert (header.spot_symbol, header.vix_symbol) == (SENSEX, VIX)
    assert header.atm_strike_paise == 8_100_000
    assert frames[0].strikes == (8_090_000, 8_100_000, 8_110_000)
    assert frames[0].calls.close[1] == 81_100
    assert frames[0].vix.close == 1225
    assert not (tmp_path / "1MIN/CHAIN/NSE/NIFTY").exists()


def test_days_without_a_spot_candle_get_no_chain_and_one_line_with_their_count(
    tmp_path,
):
    raw = Raw(tmp_path, Plain())
    keep_index(raw, NIFTY, EARLIER, {at(EARLIER, 9, 15): 25_000.0})
    keep_chain(raw, NIFTY, "NIFTY", NEAR, [25_000], (EARLIER, DAY, NEXT))
    _, said = run(tmp_path, EARLIER, NEXT)
    assert (
        read_chain_day(tmp_path, "NSE", "NIFTY", EARLIER)[0].expiry_date == "2026-12-01"
    )
    for day in (DAY, NEXT):
        assert not (tmp_path / f"1MIN/CHAIN/NSE/NIFTY/2026/{day}.bin").exists()
    missed = [line for line in said if "no spot candle" in line]
    line = (
        "1MIN CHAIN NSE NIFTY: no chain file on 2 days from 2026-11-26 to"
        " 2026-11-27: no spot candle, so no ATM"
    )
    assert missed == [line]


def test_no_chain_is_written_when_the_nearest_listed_expiry_has_no_kept_options(
    tmp_path,
):
    raw = nifty_day(tmp_path, (25_040.0,))
    keep_expiries(raw, NIFTY, [date(2026, 11, 26), NEAR])
    _, said = run(tmp_path)
    assert not (tmp_path / "1MIN/CHAIN/NSE/NIFTY/2026/2026-11-26.bin").exists()
    line = (
        "1MIN CHAIN NSE NIFTY: no chain file on 1 day from 2026-11-26 to"
        " 2026-11-26: the nearest expiry has no kept option answers"
    )
    assert [said_line for said_line in said if "no chain file" in said_line] == [line]


def test_raw_is_unchanged_and_a_rewrite_gives_the_same_bytes(nifty):
    def held():
        return {
            str(p.relative_to(nifty)): p.read_bytes()
            for p in sorted(nifty.rglob("*"))
            if p.is_file() and p.parts[len(nifty.parts)] in ("_raw", "_state")
        }

    before = held()
    run(nifty)
    path = nifty / "1MIN/CHAIN/NSE/NIFTY/2026/2026-11-26.bin"
    once = path.read_bytes()
    run(nifty)
    assert path.read_bytes() == once
    assert held() == before
