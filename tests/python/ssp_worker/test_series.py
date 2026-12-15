from dataclasses import replace
from datetime import date, timedelta

import numpy as np
import pyarrow as pa
from builders import day_row, market_row, session_dates, trade_row, view_of

from ssp_worker.inputs import read_view
from ssp_worker.series import (
    days_of,
    excess_returns,
    market_of,
    net_series,
    rates_in_force,
    trades_of,
)
from ssp_worker.volatility import market_returns

FIXTURE = [412_350, -198_700, 0, 251_900, -87_500, 0, 523_000, 166_450]
KEPT = [412_350, -198_700, 0, 251_900, -87_500, 523_000, 166_450]


def test_the_net_series_is_every_kept_day_a_removed_day_and_a_gap_left_out(folder):
    assert net_series(read_view(folder)) == KEPT


def test_the_series_is_in_date_order_and_a_kept_unknown_net_stays_unknown(folder):
    view = read_view(folder)
    shuffled = view.daily.take(pa.array([3, 0, 9, 1, 7, 2, 5, 4, 8, 6]))
    nets = shuffled.column("net_pnl").to_pylist()
    nets[1] = None
    unknown = shuffled.set_column(
        shuffled.schema.get_field_index("net_pnl"),
        "net_pnl",
        pa.array(nets, pa.int64()),
    )
    reordered = type(view)(view.record, unknown, view.trades, view.hashes)
    assert net_series(reordered) == [None] + KEPT[1:]


def test_a_view_s_days_are_the_series_with_what_each_day_traded(folder):
    days = days_of(read_view(folder))
    assert days.net.tolist() == FIXTURE
    assert days.dates[0] == date(2026, 10, 12) and days.dates[-1] == date(2026, 10, 22)
    assert days.known
    assert days.traded.tolist() == [
        True, True, False, True, True, False, True, True,
    ]  # fmt: skip
    assert days.gross.tolist() == [
        421_400, -189_650, 0, 260_950, -78_450, 0, 532_050, 175_500,
    ]  # fmt: skip
    assert days.dte.tolist() == [0, 1, 2, 3, 4, 0, 1, 3]
    assert days.labels[0] == {"trend": "up", "vix_bucket": "mid"}
    assert days.labels[2] == {}


def test_a_removed_day_books_nothing_whatever_its_row_held():
    when = session_dates(2)
    rows = [
        day_row(when[0], 500),
        day_row(when[1], 900, kept=False, removed_by="vix", status="traded"),
    ]
    days = days_of(view_of(rows))
    assert days.net.tolist() == [500, 0]
    assert days.gross.tolist() == [500, 0]
    assert days.traded.tolist() == [True, False]


def test_a_kept_day_of_unknown_net_stays_unknown_and_the_series_says_so():
    when = session_dates(2)
    days = days_of(
        view_of([day_row(when[0], 500), day_row(when[1], None, net_pnl=None)])
    )
    assert np.isnan(days.net[1])
    assert not days.known


def test_a_view_s_trades_are_in_entry_order_in_paise_each_on_its_entry_day(folder):
    trades = trades_of(read_view(folder))
    assert trades.net.tolist() == [
        412_350,
        -198_700,
        251_900,
        -87_500,
        523_000,
        166_450,
    ]
    assert trades.dates[0] == date(2026, 10, 12)
    assert trades.mae.tolist()[0] == -12_000
    assert trades.mfe.tolist()[0] == 95_000
    assert trades.holding_seconds.tolist()[0] == 3600
    assert trades.dte.tolist()[0] == 0


def test_a_trade_keeps_its_fraction_of_a_paisa_and_its_unknown_net():
    when = session_dates(3)
    rows = [
        trade_row(when[2], 7, trade_id=3),
        trade_row(when[0], 0, trade_id=1, net_pnl=1_500_000_000),
        trade_row(when[1], 0, trade_id=2, net_pnl=None),
    ]
    trades = trades_of(view_of([], rows))
    assert trades.net[0] == 1.5
    assert np.isnan(trades.net[1])
    assert trades.net[2] == 7
    assert not trades.known


RATES = [
    {"id": 2, "effective_from": "2026-02-01", "rate_ppb": 60_000_000},
    {"id": 1, "effective_from": "2026-01-01", "rate_ppb": 50_000_000},
]


def test_the_rate_in_force_is_the_latest_row_from_on_or_before_the_day():
    dates = [date(2026, 1, 1), date(2026, 1, 31), date(2026, 2, 1), date(2026, 3, 1)]
    assert rates_in_force(dates, RATES).tolist() == [0.05, 0.05, 0.06, 0.06]


def test_a_day_without_a_row_in_force_leaves_no_rate_for_any_day():
    dates = [date(2025, 12, 31), date(2026, 1, 1)]
    assert rates_in_force(dates, RATES) is None


def test_the_daily_excess_return_deducts_the_rate_over_a_from_p_over_c():
    when = session_dates(2, date(2026, 1, 5))
    view = view_of(
        [day_row(when[0], 1_000), day_row(when[1], -500)],
        capital=100_000,
        rates=RATES,
        sessions=250.0,
    )
    found = excess_returns(days_of(view), view.record)
    assert found.deducted
    expected = [0.01 - 0.05 / 250, -0.005 - 0.05 / 250]
    assert np.allclose(found.values, expected, rtol=0, atol=1e-15)


def test_a_series_with_no_rate_in_force_is_p_over_c_and_says_nothing_was_deducted():
    when = session_dates(2, date(2025, 1, 6))
    view = view_of(
        [day_row(when[0], 1_000), day_row(when[1], -500)],
        capital=100_000,
        rates=RATES,
        sessions=250.0,
    )
    found = excess_returns(days_of(view), view.record)
    assert not found.deducted
    assert np.allclose(found.values, [0.01, -0.005], rtol=0, atol=1e-15)


def test_with_no_capital_there_is_no_return_series():
    view = view_of([day_row(session_dates(1)[0], 1_000)], capital=None, rates=RATES)
    assert excess_returns(days_of(view), view.record) is None


def test_the_market_table_reads_in_date_order_with_unknown_kept_unknown():
    when = session_dates(3)
    rows = [
        market_row(when[2], 2_500_000, vix_close=1_240, realised_var_1s=0.0001),
        market_row(when[0], 2_400_000, atm_iv_close=0.125, spot_open=2_390_000),
        market_row(when[1], None),
    ]
    days = [day_row(day, 0) for day in when]
    market = market_of(view_of(days, market=rows))
    assert market.name == "NIFTY"
    assert market.dates == tuple(when)
    assert market.spot_close[0] == 24_000.0
    assert market.spot_open[0] == 23_900.0
    assert np.isnan(market.spot_close[1])
    assert market.spot_close[2] == 25_000.0
    assert market.vix_close[2] == 12.4
    assert market.realised_var[2] == 0.0001
    assert market.iv_close[0] == 0.125
    assert np.isnan(market.iv_close[2])


def test_the_market_stops_at_the_view_s_last_day_so_a_later_row_changes_nothing():
    when = session_dates(4)
    rows = [market_row(day, 2_400_000) for day in when]
    view = view_of([day_row(when[0], 5), day_row(when[1], 5)], market=rows)
    assert market_of(view).dates == tuple(when[:2])


def test_a_view_without_a_market_table_has_no_market():
    assert market_of(view_of([])) is None


def test_the_market_warms_up_on_up_to_120_sessions_before_the_first_day():
    when = session_dates(200)
    rows = [market_row(day, 2_400_000 + place) for place, day in enumerate(when)]
    view = view_of([day_row(day, 5) for day in when[-63:]], market=rows)
    for found in (market_of(view), market_of(replace(view, closed=frozenset()))):
        assert found.dates == tuple(when[-183:])
        assert (found.first_day, found.warm_up) == (when[-63], 120)
        assert found.reported(found.dates).tolist() == [False] * 120 + [True] * 63


def test_a_table_with_fewer_earlier_sessions_warms_up_on_what_it_holds():
    when = session_dates(50)
    rows = [market_row(day, 2_400_000) for day in when]
    view = view_of([day_row(day, 5) for day in when[30:]], market=rows)
    for found in (market_of(view), market_of(replace(view, closed=frozenset()))):
        assert found.dates == tuple(when)
        assert found.warm_up == 30


def test_a_view_with_no_day_reads_no_market_row():
    rows = [market_row(day, 2_400_000) for day in session_dates(3)]
    assert market_of(view_of([], market=rows)).dates == ()


def gapped(closed):
    when = session_dates(5)
    kept = [when[0], when[1], when[3], when[4]]
    rows = [
        market_row(day, 2_400_000 + 10_000 * place) for place, day in enumerate(when)
    ]
    rows = [row for row in rows if row["date"] in kept]
    view = view_of([day_row(day, 5) for day in kept], market=rows)
    return when, replace(view, closed=closed)


def test_a_session_the_market_table_lacks_is_an_unknown_row_and_no_return_spans_it():
    when, view = gapped(frozenset())
    market = market_of(view)
    assert market.dates == tuple(when)
    assert np.isnan(market.spot_close[2])
    assert market_returns(market).dates == (when[1], when[4])


def test_a_day_every_exchange_is_closed_is_no_session_and_the_return_spans_it():
    when, view = gapped(frozenset({when_of(2)}))
    market = market_of(view)
    assert market.dates == (when[0], when[1], when[3], when[4])
    assert market_returns(market).dates == (when[1], when[3], when[4])


def test_a_special_session_on_a_weekend_keeps_its_own_row():
    week = session_dates(5)
    saturday, monday = week[-1] + timedelta(days=1), week[-1] + timedelta(days=3)
    held = (*week, saturday, monday)
    rows = [market_row(day, 2_400_000) for day in held]
    view = view_of([day_row(day, 5) for day in held], market=rows)
    assert market_of(replace(view, closed=frozenset())).dates == held


def when_of(place):
    return session_dates(5)[place]


def test_a_session_run_s_days_and_trades_read_their_session_dte():
    when = session_dates(2)
    rows = [day_row(when[0], 100), day_row(when[1], 200)]
    trades = [
        trade_row(when[0], 100, trade_id=1),
        trade_row(when[1], 200, trade_id=2),
    ]
    session = {
        "days": {when[0].isoformat(): 4, when[1].isoformat(): None},
        "trades": {"1": 4, "2": None},
    }
    view = replace(view_of(rows, trades), session_dte=session)
    assert days_of(view).dte[0] == 4
    assert np.isnan(days_of(view).dte[1])
    legs = trades_of(view)
    assert legs.dte[0] == 4
    assert np.isnan(legs.dte[1])
    calendar = view_of(rows, trades)
    assert days_of(calendar).dte.tolist() == [1, 1]
    assert trades_of(calendar).dte.tolist() == [1, 1]
