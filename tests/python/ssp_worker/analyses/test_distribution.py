import json

import numpy as np
from builders import daily_view, day_row, session_dates, view_of
from conftest import RESULTS

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.distribution import ANALYSIS, compute
from ssp_worker.report import figure_spec

NETS = json.loads((RESULTS.parent / "series" / "series.json").read_text())["daily_pnl"]
NONE = Seeded("1", np.random.default_rng(1))
HISTOGRAM = "distribution_histogram"


def active():
    return np.array([net for net in NETS if net != 0], dtype=float)


def test_the_histogram_counts_every_active_day_in_rupees_and_no_normal_curve():
    output = compute(daily_view(NETS), NONE, {})
    (bars,) = figure_spec(output.figures[HISTOGRAM])["data"]
    assert sum(bars["y"]) == len(active())
    assert min(bars["x"]) >= active().min() / 100 - bars["width"]
    assert max(bars["x"]) <= active().max() / 100 + bars["width"]


def test_no_normality_test_or_q_q_plot_is_written():
    output = compute(daily_view(NETS), NONE, {})
    assert output.items == {} and output.tables == {}
    assert list(output.figures) == [HISTOGRAM]
    assert ANALYSIS.items == () and ANALYSIS.tables == ()
    assert ANALYSIS.figures == (HISTOGRAM,)


def test_a_few_days_or_days_alike_still_draw_their_histogram():
    for nets in ([100, -50, 25], [100] * 12):
        (bars,) = figure_spec(compute(daily_view(nets), NONE, {}).figures[HISTOGRAM])[
            "data"
        ]
        assert sum(bars["y"]) == len(nets)


def test_no_active_day_or_an_unknown_day_draws_nothing():
    assert compute(daily_view([0, 0, 0]), NONE, {}).figures == {}
    when = session_dates(20)
    rows = [day_row(day, 100 + index) for index, day in enumerate(when[:-1])]
    view = view_of(rows + [day_row(when[-1], None, net_pnl=None)])
    assert compute(view, NONE, {}).figures == {}
