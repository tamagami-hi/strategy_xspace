import json

import numpy as np
import pytest
from arch.bootstrap import StationaryBootstrap, optimal_block_length
from builders import daily_view, day_row, session_dates, view_of
from conftest import RESULTS

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.bootstrap import (
    CHUNK,
    FEWEST_DAYS,
    METRICS,
    block_length,
    compute,
    interval,
    leave_one_out,
    replicates,
)
from ssp_worker.headline import frame_of, measures, observed
from ssp_worker.inputs import InputRefused, read_view
from ssp_worker.report import figure_spec

SERIES = json.loads((RESULTS.parent / "series" / "series.json").read_text())
NETS = SERIES["daily_pnl"]
CAPITAL = 5_000_000
RATE = [{"id": 1, "effective_from": "2025-01-01", "rate_ppb": 55_000_000}]
SEED = "42"


def seeded(seed=7):
    return Seeded(SEED, np.random.default_rng(seed))


@pytest.fixture
def view():
    return daily_view(NETS, capital=CAPITAL, rates=RATE, sessions=248.0)


@pytest.mark.parametrize("metric", ["sharpe", "net_pnl", "calmar", "win_rate", "es_95"])
def test_each_interval_equals_arch_s_own_bca_on_the_fixed_series(view, metric):
    frame = frame_of(view)
    block = 3.0

    def statistic(index):
        return np.array([measures(frame, index[None, :])[metric][0]])

    sampler = StationaryBootstrap(
        block, np.arange(len(NETS)), seed=np.random.default_rng(11)
    )
    low, high = sampler.conf_int(statistic, reps=999, method="bca")[:, 0]
    drawn = replicates(frame, block, 999, np.random.default_rng(11))
    jackknife = leave_one_out(frame)
    found, method, defined = interval(
        drawn[metric], observed(frame)[metric], jackknife[metric]
    )
    assert method == "bca" and defined == 999
    assert found == pytest.approx([low, high], rel=1e-12)


def test_a_replicate_with_no_value_is_left_out_and_counted():
    values = np.array([1.0, 2.0, np.nan, np.inf, 3.0, 4.0])
    jackknife = np.array([np.nan, 1.0])
    found, method, defined = interval(values, 2.5, jackknife)
    assert defined == 4
    assert method == "percentile"
    assert found == pytest.approx(np.percentile([1.0, 2.0, 3.0, 4.0], [2.5, 97.5]))


def test_replicates_past_a_chunk_are_arch_s_own_draws(view):
    frame = frame_of(view)
    reps = CHUNK * 2 + 7
    sampler = StationaryBootstrap(
        2.5, np.arange(len(NETS)), seed=np.random.default_rng(3)
    )
    expected = sampler.apply(lambda index: frame.net[index].sum(), reps)[:, 0]
    drawn = replicates(frame, 2.5, reps, np.random.default_rng(3))
    assert drawn["net_pnl"].tolist() == expected.tolist()


def test_the_block_length_is_politis_white_s_stationary_one_floored_at_one():
    shocks = np.random.default_rng(9).normal(size=200)
    persistent = np.array(
        [sum(0.6**lag * shocks[t - lag] for lag in range(t + 1)) for t in range(200)]
    )
    lengths = optimal_block_length(persistent).iloc[0]
    assert lengths["stationary"] > 1 and lengths["stationary"] != lengths["circular"]
    assert block_length(persistent) == lengths["stationary"]
    assert block_length(np.array(NETS, dtype=float)) == 1.0


def test_the_bootstrap_of_the_mean_centres_on_the_sample_total(view):
    frame = frame_of(view)
    drawn = replicates(frame, 3.0, 4000, np.random.default_rng(5))["net_pnl"]
    error = drawn.std(ddof=1) / np.sqrt(len(drawn))
    assert abs(drawn.mean() - sum(NETS)) < 4 * error


def test_an_item_carries_its_interval_block_reps_and_seed(view):
    output = compute(view, seeded(), {"reps": 299})
    sharpe = output.items["bootstrap.sharpe"]
    frame = frame_of(view)
    assert sharpe["value"] == pytest.approx(observed(frame)["sharpe"], rel=1e-12)
    assert sharpe["n"] == len(NETS)
    assert sharpe["seed"] == SEED
    low, high = sharpe["ci"]
    assert low < sharpe["value"] < high
    assert sharpe["params"]["reps"] == 299
    assert sharpe["params"]["block"] == 1.0
    assert sharpe["unit"] == f"annualised, π = {observed(frame)['pi']:.2f}"
    assert "label" not in sharpe["params"]
    assert output.items["bootstrap.win_rate"]["n"] == observed(frame)["trades"]
    assert set(output.items) == {f"bootstrap.{m}" for m in METRICS}


def test_a_drawdown_is_said_to_be_a_scenario_not_a_parameter(view):
    output = compute(view, seeded(), {"reps": 99})
    reading = output.items["bootstrap.max_drawdown"]["params"]["reading"]
    assert reading.startswith("a scenario distribution")
    assert "reading" not in output.items["bootstrap.sharpe"]["params"]


def test_its_table_lists_every_metric_and_its_figures_validate(view):
    output = compute(view, seeded(), {"reps": 99})
    rows = output.tables["bootstrap"].to_pylist()
    assert [row["metric"] for row in rows] == list(METRICS)
    sharpe = next(row for row in rows if row["metric"] == "sharpe")
    item = output.items["bootstrap.sharpe"]
    assert [sharpe["low"], sharpe["high"]] == item["ci"]
    assert set(output.figures) == {
        "bootstrap_net_pnl",
        "bootstrap_max_drawdown",
        "bootstrap_sharpe",
        "bootstrap_calmar",
    }
    for figure in output.figures.values():
        spec = figure_spec(figure)
        assert spec["data"][0]["type"] == "bar"
        assert len(spec["layout"]["shapes"]) == 3


def test_the_same_seed_gives_the_same_items_and_another_seed_others(view):
    first = compute(view, seeded(1), {"reps": 99}).items
    again = compute(view, seeded(1), {"reps": 99}).items
    other = compute(view, seeded(2), {"reps": 99}).items
    assert first == again
    assert first["bootstrap.sharpe"]["ci"] != other["bootstrap.sharpe"]["ci"]


def test_without_capital_a_ratio_is_null_and_names_what_it_needs():
    view = daily_view(NETS, sessions=248.0)
    items = compute(view, seeded(), {"reps": 99}).items
    assert items["bootstrap.sharpe"]["value"] is None
    assert items["bootstrap.sharpe"]["needs"] == "capital"
    assert items["bootstrap.sharpe"]["ci"] is None
    assert items["bootstrap.net_pnl"]["ci"] is not None
    assert "needs" not in items["bootstrap.net_pnl"]
    assert items["bootstrap.calmar"]["ci"] is not None


def test_with_no_rate_in_force_the_ratio_says_nothing_was_deducted():
    view = daily_view(NETS, capital=CAPITAL, rates=[], sessions=248.0)
    items = compute(view, seeded(), {"reps": 99}).items
    assert items["bootstrap.sharpe"]["params"]["label"].startswith("Sharpe of P&L")


def test_an_extreme_with_no_bias_correction_falls_to_the_percentile_interval(view):
    items = compute(view, seeded(), {"reps": 299}).items
    assert items["bootstrap.worst_day"]["params"]["interval"] == "percentile"
    assert items["bootstrap.sharpe"]["params"]["interval"] == "bca"


def test_a_short_series_keeps_its_values_and_has_no_interval():
    view = daily_view([100, -50, 25] * 3, sessions=248.0)
    assert 9 < FEWEST_DAYS
    output = compute(view, seeded(), {"reps": 99})
    net = output.items["bootstrap.net_pnl"]
    assert (net["value"], net["ci"], net["seed"]) == (225, None, None)
    assert net["params"]["reason"] == "fewer than 11 days: 9"
    assert output.tables == {} and output.figures == {}


def test_a_flat_series_has_no_interval_and_does_not_fail():
    output = compute(daily_view([0] * 30, sessions=248.0), seeded(), {"reps": 99})
    found = output.items["bootstrap.net_pnl"]
    assert (found["value"], found["ci"]) == (0, None)
    assert found["params"]["reason"] == "the daily net P&L does not vary"


def test_a_metric_with_no_value_and_no_block_says_why_it_has_no_value():
    output = compute(daily_view([0] * 30, sessions=248.0), seeded(), {"reps": 99})
    assert output.items["bootstrap.win_rate"]["params"]["reason"] == "no trades"
    assert output.items["bootstrap.calmar"]["params"]["reason"] == "no drawdown"


def test_an_unknown_day_leaves_every_item_null_with_its_reason():
    when = session_dates(20)
    rows = [day_row(day, 100) for day in when[:-1]]
    rows.append(day_row(when[-1], None, net_pnl=None))
    items = compute(view_of(rows, sessions=248.0), seeded(), {"reps": 99}).items
    assert items["bootstrap.net_pnl"]["value"] is None
    assert items["bootstrap.net_pnl"]["ci"] is None
    assert items["bootstrap.net_pnl"]["params"]["reason"] == "a day of unknown P&L"


def test_a_view_with_no_session_day_has_no_items():
    assert compute(view_of([], sessions=None), seeded(), {}).items == {}


def test_the_fixture_view_is_too_short_for_an_interval(folder):
    output = compute(read_view(folder), seeded(), {})
    assert output.items["bootstrap.net_pnl"]["value"] == 1_067_500
    assert output.items["bootstrap.net_pnl"]["ci"] is None


@pytest.mark.parametrize("reps", [0, -1, 1.5, "99", True])
def test_reps_that_are_not_a_whole_number_are_refused(view, reps):
    with pytest.raises(InputRefused, match="bootstrap's reps"):
        compute(view, seeded(), {"reps": reps})
