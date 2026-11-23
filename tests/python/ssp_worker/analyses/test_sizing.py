import numpy as np
import pytest
from builders import daily_view, day_row, fixed_series, session_dates, view_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.sizing import (
    GRID,
    compute,
    continuous_kelly,
    discrete_kelly,
    empirical_kelly,
    growth,
    lowest_paths,
    optimal_f,
)
from ssp_worker.report import figure_spec

NETS = fixed_series()["daily_pnl"]
WINNING = [net + 40_000 if net else 0 for net in NETS]
CAPITAL = 5_000_000
RATE = [{"id": 1, "effective_from": "2025-01-01", "rate_ppb": 55_000_000}]
SESSIONS = 248.0


def seeded(seed=1):
    return Seeded("9", np.random.default_rng(seed))


def view_of_days(nets=WINNING, capital=CAPITAL):
    return daily_view(nets, capital=capital, rates=RATE, sessions=SESSIONS)


def test_discrete_kelly_is_p_minus_q_over_b():
    nets = np.array([2.0] * 6 + [-1.0] * 4)
    assert discrete_kelly(nets) == pytest.approx(0.6 - 0.4 / 2)
    even = np.array([1.0] * 6 + [-1.0] * 4)
    assert discrete_kelly(even) == pytest.approx(0.2)


def test_a_zero_trade_is_no_bet_and_one_side_alone_has_no_kelly():
    assert discrete_kelly(np.array([1.0, 1.0, 1.0, -1.0, 0.0])) == pytest.approx(0.5)
    assert discrete_kelly(np.array([1.0, 2.0])) is None
    assert discrete_kelly(np.array([-1.0, -2.0])) is None


def test_continuous_kelly_is_the_excess_mean_over_the_variance():
    returns = np.array([0.02, -0.01, 0.015, -0.005, 0.01])
    expected = (returns.mean() - 0.001) / returns.var(ddof=1)
    assert continuous_kelly(returns, 0.001) == pytest.approx(expected)
    assert continuous_kelly(np.full(4, 0.01), 0.0) is None


def test_the_empirical_kelly_is_the_top_of_the_growth_curve_on_a_dense_grid():
    returns = np.array(WINNING, dtype=float) / CAPITAL
    found = empirical_kelly(returns)
    ceiling = 1 / abs(returns.min())
    best = max(
        np.linspace(0, ceiling * 0.999, 4001), key=lambda scale: growth(scale, returns)
    )
    assert found == pytest.approx(best, rel=2e-3)
    assert growth(found, returns) >= growth(best, returns) - 1e-12


def test_half_kelly_earns_about_three_quarters_of_the_growth():
    returns = np.tile([0.012, -0.01], 40)
    kelly = empirical_kelly(returns)
    assert growth(kelly / 2, returns) / growth(kelly, returns) == pytest.approx(
        0.75, abs=0.01
    )


def test_a_series_that_loses_on_average_supports_no_size():
    assert empirical_kelly(np.array([-0.02, 0.01, -0.01])) == 0.0


def test_a_series_that_never_loses_has_no_ceiling_and_no_kelly():
    assert empirical_kelly(np.array([0.01, 0.02])) is None


def test_optimal_f_is_vince_s_worked_example():
    trades = np.array([9.0, 18, 7, 1, 10, -5, -3, -17, -7])
    share, geometric, worst = optimal_f(trades)
    assert share == pytest.approx(0.24, abs=0.005)
    assert worst == 17
    hpr = 1 + share * trades / 17
    assert geometric == pytest.approx(np.prod(hpr) ** (1 / 9), rel=1e-12)


def test_optimal_f_is_the_top_of_the_terminal_wealth_on_a_grid():
    trades = np.array(WINNING, dtype=float)
    trades = trades[trades != 0]
    worst = abs(trades.min())

    def wealth(share):
        return np.log1p(share * trades / worst).sum()

    best = max(np.linspace(0, 0.9999, 20_001), key=wealth)
    assert optimal_f(trades)[0] == pytest.approx(best, abs=1e-3)


def test_with_no_loss_or_no_profit_there_is_no_optimal_f():
    assert optimal_f(np.array([1.0, 2.0])) is None
    assert optimal_f(np.array([1.0, -2.0])) is None


def test_the_lowest_equity_of_each_path_is_of_its_own_cumulative_sum():
    nets = np.array([-5.0, 3.0])
    lowest = lowest_paths(nets, 4000, np.random.default_rng(1))
    assert set(lowest.tolist()) == {3.0, -2.0, -5.0, -10.0}
    assert (lowest == -10).mean() == pytest.approx(0.25, abs=0.04)


def test_the_curve_runs_to_twice_kelly_with_growth_and_ruin_at_each_multiple():
    output = compute(view_of_days(), seeded(), {"reps": 2000})
    rows = output.tables["sizing_curve"].to_pylist()
    kelly = output.items["sizing.kelly_empirical"]["value"]
    assert len(rows) == GRID
    assert rows[0]["multiple"] == 0 and rows[0]["growth"] == 0 and rows[0]["ruin"] == 0
    assert rows[-1]["multiple"] == pytest.approx(
        min(2 * kelly, 1 / abs(min(WINNING) / CAPITAL) * (1 - 1e-9))
    )
    ruin = [row["ruin"] for row in rows]
    assert ruin == sorted(ruin)
    for row in rows:
        assert row["ruin_low"] <= row["ruin"] <= row["ruin_high"]
    peak = max(rows, key=lambda row: row["growth"])
    assert peak["multiple"] == pytest.approx(kelly, rel=0.15)


def test_ruin_at_each_multiple_is_that_size_of_the_same_lowest_equity():
    level = 0.02
    output = compute(view_of_days(), seeded(), {"reps": 3000, "ruin_level": level})
    rows = output.tables["sizing_curve"].to_pylist()
    rng = seeded().rng
    lowest = lowest_paths(np.array(WINNING, dtype=float), 3000, rng)
    for row in rows:
        expected = (row["multiple"] * lowest <= -level * CAPITAL).mean()
        assert row["ruin"] == expected
    assert 0 < rows[2]["ruin"] < rows[-1]["ruin"]


def test_the_ruin_level_is_the_job_s_and_named_and_a_tighter_level_ruins_sooner():
    total = compute(view_of_days(), seeded(), {"reps": 2000})
    tight = compute(view_of_days(), seeded(), {"reps": 2000, "ruin_level": 0.1})
    assert total.items["sizing.ruin"]["params"]["ruin_level"] == 1.0
    assert tight.items["sizing.ruin"]["params"]["ruin_level"] == 0.1
    assert tight.items["sizing.ruin"]["value"] > total.items["sizing.ruin"]["value"]


def test_half_and_quarter_kelly_and_the_warning_are_stated():
    found = compute(view_of_days(), seeded(), {"reps": 200}).items
    empirical = found["sizing.kelly_empirical"]
    assert empirical["params"]["half"] == pytest.approx(empirical["value"] / 2)
    assert empirical["params"]["quarter"] == pytest.approx(empirical["value"] / 4)
    assert empirical["params"]["reading"].startswith("guidance beside the result")
    assert found["sizing.optimal_f"]["params"]["reading"].startswith("guidance")


def test_the_continuous_kelly_takes_off_the_rate_in_force():
    found = compute(view_of_days(), seeded(), {"reps": 50}).items
    returns = np.array(WINNING, dtype=float) / CAPITAL
    expected = (returns.mean() - 0.055 / SESSIONS) / returns.var(ddof=1)
    assert found["sizing.kelly_continuous"]["value"] == pytest.approx(
        expected, rel=1e-9
    )


def test_the_figure_marks_quarter_half_and_full_kelly():
    output = compute(view_of_days(), seeded(), {"reps": 100})
    kelly = output.items["sizing.kelly_empirical"]["value"]
    spec = figure_spec(output.figures["sizing_curve"])
    marks = [shape["x0"] for shape in spec["layout"]["shapes"]]
    assert marks == pytest.approx([kelly / 4, kelly / 2, kelly])


def test_the_same_seed_gives_the_same_curve():
    first = compute(view_of_days(), seeded(3), {"reps": 200}).tables["sizing_curve"]
    again = compute(view_of_days(), seeded(3), {"reps": 200}).tables["sizing_curve"]
    assert first.to_pylist() == again.to_pylist()


def test_without_capital_the_trades_stand_and_the_rest_needs_it():
    items = compute(daily_view(WINNING, sessions=SESSIONS), seeded(), {}).items
    assert items["sizing.kelly_continuous"]["needs"] == "capital"
    assert items["sizing.kelly_empirical"]["needs"] == "capital"
    assert items["sizing.kelly_discrete"]["value"] is not None


def test_a_series_that_supports_no_size_draws_no_curve():
    losing = [net - 90_000 if net else 0 for net in NETS]
    output = compute(view_of_days(losing), seeded(), {"reps": 50})
    assert output.items["sizing.kelly_empirical"]["value"] == 0.0
    assert output.tables == {} and output.figures == {}


def an_unknown_day():
    when = session_dates(12)
    rows = [day_row(day, 100 + place) for place, day in enumerate(when[:-1])]
    rows.append(day_row(when[-1], 5, net_pnl=None))
    return view_of(rows, capital=CAPITAL, rates=RATE, sessions=SESSIONS)


@pytest.mark.parametrize(
    ("view", "reason"),
    [
        (an_unknown_day(), "a day of unknown P&L"),
        (view_of_days([100, -50, 25]), "fewer than 11 days: 3"),
        (view_of_days([0] * 20), "the days do not vary"),
    ],
    ids=["an unknown day", "a short series", "a flat series"],
)
@pytest.mark.parametrize("key", ["kelly_continuous", "kelly_empirical"])
def test_a_series_with_no_kelly_says_the_one_reason_that_applies(view, reason, key):
    found = compute(view, seeded(), {}).items[f"sizing.{key}"]
    assert found["value"] is None
    assert found["params"]["reason"] == reason
