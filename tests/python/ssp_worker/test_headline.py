import math
import statistics

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, trade_row, view_of
from scipy import stats

from ssp_worker.headline import (
    Z_95,
    frame_of,
    measures,
    min_track_record,
    observed,
    probabilistic_sharpe,
)
from ssp_worker.inputs import read_view

NETS = [
    412_350, -198_700, 0, 251_900, -87_500, 0, 523_000, 166_450,
    -301_200, 98_000, 12_500, -45_000, 0, 77_700, -160_400, 230_100,
]  # fmt: skip
CAPITAL = 50_000_000
RATE = [{"id": 1, "effective_from": "2025-01-01", "rate_ppb": 55_000_000}]
SESSIONS = 248.0


def one(frame, name):
    return observed(frame)[name]


def plain_drawdown(nets):
    equity = peak = deepest = 0.0
    for net in nets:
        equity += net
        peak = max(peak, equity)
        deepest = max(deepest, peak - equity)
    return deepest


def excess_of(nets):
    return [net / CAPITAL - 0.055 / SESSIONS for net in nets]


@pytest.fixture
def frame():
    return frame_of(daily_view(NETS, capital=CAPITAL, rates=RATE, sessions=SESSIONS))


def test_the_fixture_view_s_headlines_are_those_worked_by_hand(folder):
    found = observed(frame_of(read_view(folder)))
    assert found["net_pnl"] == 1_067_500
    assert (
        found["gross_pnl"] == 421_400 - 189_650 + 260_950 - 78_450 + 532_050 + 175_500
    )
    assert found["trades"] == 6
    assert found["days_total"] == 8
    assert found["days_traded"] == 6
    assert found["pi"] == 6 / 8
    assert found["win_rate"] == 4 / 6
    assert found["avg_win"] == 1_353_700 / 4
    assert found["avg_loss"] == -286_200 / 2
    assert found["best_day"] == 523_000
    assert found["worst_day"] == -198_700
    assert found["max_drawdown"] == 198_700
    assert found["max_drawdown_trading_days"] == 3


@pytest.mark.parametrize(
    ("nets", "depth", "days"),
    [
        ([100, -30, 40, -10], 30, 2),
        ([-20, -30, 60], 50, 3),
        ([50, -80, 10], 80, 2),
        ([0, 10, 20], 0, 0),
        ([10, 0, -10, 15, -5], 10, 2),
    ],
)
def test_the_deepest_episode_runs_from_its_peak_to_recovery_or_the_last_day(
    nets, depth, days
):
    found = observed(frame_of(daily_view(nets)))
    assert found["max_drawdown"] == depth
    assert found["max_drawdown_trading_days"] == days


def test_sharpe_sortino_and_calmar_are_the_plan_s_formulas(frame):
    excess = excess_of(NETS)
    sharpe = statistics.mean(excess) / statistics.stdev(excess) * math.sqrt(SESSIONS)
    downside = math.sqrt(sum(min(e, 0.0) ** 2 for e in excess) / len(excess))
    sortino = statistics.mean(excess) / downside * math.sqrt(SESSIONS)
    calmar = SESSIONS * statistics.mean(NETS) / plain_drawdown(NETS)
    assert one(frame, "sharpe") == pytest.approx(sharpe, rel=1e-12)
    assert one(frame, "sortino") == pytest.approx(sortino, rel=1e-12)
    assert one(frame, "calmar") == pytest.approx(calmar, rel=1e-12)


def test_the_probabilistic_sharpe_and_its_track_record_use_the_daily_ratio(frame):
    excess = np.array(excess_of(NETS))
    ratio = excess.mean() / excess.std(ddof=1)
    skew = stats.skew(excess)
    kurtosis = stats.kurtosis(excess, fisher=False)
    spread = 1 - skew * ratio + (kurtosis - 1) / 4 * ratio**2
    psr = statistics.NormalDist().cdf(
        ratio * math.sqrt(len(NETS) - 1) / math.sqrt(spread)
    )
    trl = 1 + spread * (statistics.NormalDist().inv_cdf(0.95) / ratio) ** 2
    assert one(frame, "psr_0") == pytest.approx(psr, rel=1e-12)
    assert one(frame, "min_trl") == pytest.approx(trl, rel=1e-12)


def test_the_paper_s_track_record_for_two_against_one_is_2_73_years():
    sr, target = 2 / math.sqrt(252), 1 / math.sqrt(252)
    years = min_track_record(sr, 0.0, 3.0, target) / 252
    assert years == pytest.approx(2.73, abs=0.005)


@pytest.mark.parametrize(("skew", "kurtosis", "sessions"), [(0, 3, 171), (-2, 10, 219)])
def test_the_validation_reference_s_track_records_against_zero(
    skew, kurtosis, sessions
):
    found = min_track_record(2 / math.sqrt(250), skew, kurtosis, 0.0)
    assert found == pytest.approx(sessions, abs=1)


@pytest.mark.parametrize("sessions", [68, 55])
def test_the_sharpe_that_reaches_psr_of_0_95_solves_equation_11(sessions):
    z = statistics.NormalDist().inv_cdf(0.95)
    ratio = z / math.sqrt(sessions - 1 - z**2 / 2)
    found = probabilistic_sharpe(ratio, sessions, 0.0, 3.0, 0.0)
    assert found == pytest.approx(0.95, abs=1e-12)


def test_a_negative_spread_has_no_track_record_as_in_rust():
    ratio, skew, kurtosis = 0.5, 4.0, 1.0
    assert 1 - skew * ratio + (kurtosis - 1) / 4 * ratio**2 < 0
    assert math.isnan(min_track_record(ratio, skew, kurtosis))


def test_z_95_is_the_one_sided_normal_quantile():
    assert Z_95 == pytest.approx(statistics.NormalDist().inv_cdf(0.95), abs=1e-12)


def test_a_ratio_without_capital_is_unknown_and_rupee_figures_stay(frame):
    found = observed(frame_of(daily_view(NETS, sessions=SESSIONS)))
    for name in ("sharpe", "sortino", "psr_0", "min_trl"):
        assert math.isnan(found[name])
    assert found["net_pnl"] == sum(NETS)
    assert found["calmar"] == pytest.approx(one(frame, "calmar"), rel=1e-12)


def test_a_series_that_does_not_earn_has_no_track_record_length():
    nets = [-100, 50, -80, 20, -60, 10]
    found = observed(frame_of(daily_view(nets, capital=CAPITAL, sessions=SESSIONS)))
    assert found["sharpe"] < 0
    assert math.isnan(found["min_trl"])


def test_an_unknown_day_leaves_every_figure_resting_on_it_unknown():
    when = session_dates(3)
    rows = [
        day_row(when[0], 100),
        day_row(when[1], None, net_pnl=None),
        day_row(when[2], 50),
    ]
    found = observed(frame_of(view_of(rows, capital=CAPITAL, sessions=SESSIONS)))
    for name in ("net_pnl", "max_drawdown", "sharpe", "best_day", "calmar"):
        assert math.isnan(found[name])


def test_an_unknown_trade_leaves_the_trade_figures_unknown():
    when = session_dates(2)
    rows = [day_row(when[0], 100), day_row(when[1], 50)]
    trades = [trade_row(when[0], 100, trade_id=1), trade_row(when[1], 0, net_pnl=None)]
    found = observed(frame_of(view_of(rows, trades)))
    for name in (
        "win_rate",
        "avg_win",
        "avg_loss",
        "profit_factor",
        "expectancy_trade",
    ):
        assert math.isnan(found[name])
    assert found["trades"] == 2
    assert found["net_pnl"] == 150


def test_a_side_with_no_trades_has_no_average():
    found = observed(frame_of(daily_view([100, 200])))
    assert math.isnan(found["avg_loss"])
    assert math.isnan(found["profit_factor"])
    assert found["avg_win"] == 150


def test_the_trade_figures_count_each_trade_on_its_entry_day():
    when = session_dates(2)
    rows = [day_row(when[0], 100, trades=2), day_row(when[1], -40)]
    trades = [
        trade_row(when[0], 150, trade_id=1),
        trade_row(when[0], -50, trade_id=2),
        trade_row(when[1], -40, trade_id=3),
    ]
    found = observed(frame_of(view_of(rows, trades)))
    assert found["trades"] == 3
    assert found["win_rate"] == 1 / 3
    assert found["avg_loss"] == -45
    assert found["profit_factor"] == 150 / 90
    assert found["expectancy_trade"] == 20


def test_expected_shortfall_is_the_mean_of_the_days_at_or_below_the_quantile():
    found = observed(frame_of(daily_view(list(range(-10, 11)))))
    assert found["es_95"] == 9.5


def test_each_row_of_an_index_measures_the_series_it_picks(frame):
    index = np.array([[0, 1, 2, 3], [3, 3, 1, 6], [6, 7, 8, 8]])
    found = measures(frame, index)
    for row, picks in enumerate(index):
        nets = [NETS[pick] for pick in picks]
        assert found["net_pnl"][row] == sum(nets)
        assert found["max_drawdown"][row] == plain_drawdown(nets)
        excess = excess_of(nets)
        expected = statistics.mean(excess) / statistics.stdev(excess)
        assert found["sharpe"][row] == pytest.approx(
            expected * math.sqrt(SESSIONS), rel=1e-12
        )
