from datetime import date

import numpy as np

from ssp_worker.analyses.breaks import run_length_figure
from ssp_worker.figures.bars import bars
from ssp_worker.figures.calendar import calendar_heatmap, heatmap, monthly_heatmap
from ssp_worker.figures.diagnostics import correlogram
from ssp_worker.figures.fan import fan_chart
from ssp_worker.figures.lines import lines
from ssp_worker.report import figure_spec

LABELS = "category"
BANDS = (5, 25, 50, 75, 95)


def axis(figure, name: str) -> dict:
    return figure_spec(figure)["layout"].get(f"{name}axis", {})


def fan(steps: np.ndarray):
    percentiles = {band: np.zeros(len(steps)) for band in BANDS}
    return fan_chart(steps, percentiles, "Equity", "trade", "₹")


def test_the_monthly_heatmap_prints_each_year_as_a_label_and_keeps_its_number():
    figure = monthly_heatmap([date(2025, 12, 31), date(2026, 1, 2)], [1.0, -2.0])
    assert axis(figure, "y").get("type") == LABELS
    assert figure_spec(figure)["data"][0]["y"] == [2025, 2026]


def test_a_heatmap_reads_its_rows_and_columns_as_labels():
    cells = [[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]]
    figure = heatmap(["0.5", "1"], ["0", "6", "7+"], cells, "Score", "sl", "tp")
    assert axis(figure, "x").get("type") == LABELS
    assert axis(figure, "y").get("type") == LABELS


def test_the_calendar_keeps_its_weeks_as_dates_and_its_weekdays_as_labels():
    figure = calendar_heatmap([date(2026, 10, 26), date(2026, 11, 2)], [1.0, 2.0])
    assert "type" not in axis(figure, "x")
    assert axis(figure, "y").get("type") == LABELS


def test_bars_read_their_buckets_as_labels():
    figure = bars(["0", "1", "7+"], [1.0, 2.0, 3.0], "Net P&L", "days to expiry", "₹")
    assert axis(figure, "x").get("type") == LABELS


def test_the_correlogram_reads_its_lags_as_labels():
    figure = correlogram([1, 2, 3], [0.1, -0.2, 0.05], 0.3, "Autocorrelation")
    assert axis(figure, "x").get("type") == LABELS


def test_a_line_figure_reads_its_x_as_labels_only_when_asked():
    asked = lines([0, 1], {"sl": [20, 10]}, "Chosen", "window", "value", labels=("x",))
    assert axis(asked, "x").get("type") == LABELS
    dated = lines(
        ["2026-10-01", "2026-10-02"], {"net": [1, 2]}, "Equity", "session", "₹"
    )
    assert "type" not in axis(dated, "x")


def test_a_line_with_no_known_value_is_not_drawn():
    series = {
        "known": [None, 2.0],
        "absent": [None, None],
        "not a number": [float("nan"), np.float64("nan")],
        "words": ["09:20", None],
        "empty": [],
    }
    figure = lines(["a", "b"], series, "Title", "session", "₹")
    assert [trace.name for trace in figure.data] == ["known", "words"]


def test_the_run_lengths_are_labels():
    figure = run_length_figure(["2026-10-01", "2026-10-02"], np.full((2, 3), 1 / 3))
    assert axis(figure, "y").get("type") == LABELS


def test_a_short_fan_ticks_each_trade_and_a_long_one_keeps_plotly_s_whole_ticks():
    assert axis(fan(np.arange(1, 4)), "x").get("dtick") == 1
    assert axis(fan(np.arange(1, 11)), "x").get("dtick") == 1
    assert "dtick" not in axis(fan(np.arange(1, 12)), "x")
