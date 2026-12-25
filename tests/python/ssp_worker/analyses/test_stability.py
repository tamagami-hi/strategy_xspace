import json
import math

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, view_of
from conftest import RESULTS
from scipy import stats

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.stability import WINDOW, compute, cusum_path
from ssp_worker.inputs import read_view
from ssp_worker.report import figure_spec

NETS = json.loads((RESULTS.parent / "series" / "series.json").read_text())["daily_pnl"]
NONE = Seeded("1", np.random.default_rng(1))
CAPITAL = 5_000_000
SESSIONS = 248.0
CUSUM = "stability.cusum"


def values():
    return np.array(NETS, dtype=float)


def test_cusum_is_the_scaled_supremum_against_the_brownian_bridge():
    residuals = values() - values().mean()
    sup = np.abs(np.cumsum(residuals)).max()
    sup /= residuals.std(ddof=1) * math.sqrt(len(NETS))
    found = compute(daily_view(NETS), NONE, {}).items[CUSUM]
    assert found["params"]["statistic"] == pytest.approx(sup, rel=1e-9)
    assert found["value"] == pytest.approx(stats.kstwobign.sf(sup), rel=1e-6)


def test_a_broken_mean_is_seen_by_the_cusum_and_a_stable_one_is_not():
    noise = np.random.default_rng(2).normal(size=120) * 1000
    broken = noise + np.where(np.arange(120) < 60, 1500.0, -1500.0)
    assert compute(daily_view(broken.tolist()), NONE, {}).items[CUSUM]["value"] < 0.01
    assert compute(daily_view(noise.tolist()), NONE, {}).items[CUSUM]["value"] > 0.05


def test_the_cusum_path_ends_at_zero_and_peaks_at_the_statistic():
    path = cusum_path(values())
    found = compute(daily_view(NETS), NONE, {}).items[CUSUM]
    assert path[-1] == pytest.approx(0, abs=1e-9)
    assert np.abs(path).max() == pytest.approx(found["params"]["statistic"], rel=1e-9)


def test_each_rolling_row_is_the_window_ending_on_its_day():
    view = daily_view(NETS, capital=CAPITAL, sessions=SESSIONS)
    rows = compute(view, NONE, {}).tables["stability_rolling"].to_pylist()
    assert len(rows) == len(NETS) - WINDOW + 1
    for offset in (0, 7, len(rows) - 1):
        window = values()[offset : offset + WINDOW]
        assert rows[offset]["mean"] == pytest.approx(window.mean(), rel=1e-12)
        assert rows[offset]["volatility"] == pytest.approx(
            window.std(ddof=1), rel=1e-12
        )
    assert rows[0]["date"] == session_dates(WINDOW)[-1]


def test_the_rolling_sharpe_is_left_to_edge_stability():
    output = compute(daily_view(NETS, capital=CAPITAL, sessions=SESSIONS), NONE, {})
    assert "sharpe" not in output.tables["stability_rolling"].column_names
    assert "stability_sharpe" not in output.figures


def test_every_figure_validates_and_the_band_is_drawn():
    view = daily_view(NETS, capital=CAPITAL, sessions=SESSIONS)
    output = compute(view, NONE, {})
    assert set(output.figures) == {"stability_rolling", "stability_cusum"}
    specs = {name: figure_spec(figure) for name, figure in output.figures.items()}
    levels = [shape["y0"] for shape in specs["stability_cusum"]["layout"]["shapes"]]
    assert levels == [1.36, -1.36]
    titles = {name: spec["layout"]["title"]["text"] for name, spec in specs.items()}
    assert titles["stability_rolling"] == "The average day over each 20 days"
    rolling = specs["stability_rolling"]["data"][0]
    assert rolling["y"][0] == pytest.approx(values()[:WINDOW].mean() / 100)


@pytest.mark.parametrize(
    ("nets", "reason"),
    [([1, 2, 3], "fewer than 20 days"), ([0] * 30, "the days do not vary")],
)
def test_too_little_to_test_is_null_with_its_reason(nets, reason):
    output = compute(daily_view(nets), NONE, {})
    assert output.items[CUSUM]["value"] is None
    assert output.items[CUSUM]["params"]["reason"] == reason
    assert output.tables == {} and output.figures == {}


def test_an_unknown_day_leaves_the_tests_null():
    when = session_dates(25)
    rows = [day_row(day, 100 + index) for index, day in enumerate(when[:-1])]
    view = view_of(rows + [day_row(when[-1], None, net_pnl=None)])
    assert compute(view, NONE, {}).items[CUSUM]["value"] is None


def test_the_fixture_view_is_too_short(folder):
    assert compute(read_view(folder), NONE, {}).items[CUSUM]["value"] is None


def test_no_unit_root_or_level_stationarity_test_is_written():
    output = compute(daily_view(NETS, capital=CAPITAL, sessions=SESSIONS), NONE, {})
    assert list(output.items) == [CUSUM]
