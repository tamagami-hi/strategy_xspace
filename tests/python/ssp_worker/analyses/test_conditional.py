import statistics

import numpy as np
import pytest
from builders import day_row, session_dates, trade_row, view_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.conditional import compute
from ssp_worker.conditional import mean_durations, transition_rows
from ssp_worker.inputs import read_view
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
NETS = [300, -100, 200, 0, -400, 150, 50, -250, 600, 100]
MARKS = ["up", "up", "down", "down", "down", "up", "flat", None, "up", "up"]
CAPITAL = 1_000_000
SESSIONS = 250.0


def labelled_view():
    when = session_dates(len(NETS))
    rows, trades = [], []
    for index, (day, net, mark) in enumerate(zip(when, NETS, MARKS)):
        labels = [] if mark is None else [("trend", mark)]
        rows.append(day_row(day, net, regime_labels=labels, dte_nearest=index % 4))
        if net:
            trades.append(trade_row(day, net, trade_id=index + 1))
    return view_of(rows, trades, capital=CAPITAL, sessions=SESSIONS)


def row_for(output, label):
    rows = output.tables["conditional"].to_pylist()
    return next(row for row in rows if row["label"] == label)


def test_each_label_s_row_is_worked_from_its_own_days():
    row = row_for(compute(labelled_view(), NONE, {}), "up")
    nets = [300, -100, 150, 600, 100]
    assert row["regime"] == "trend"
    assert row["days"] == 5
    assert row["net_pnl"] == sum(nets)
    assert row["mean_net_pnl"] == statistics.mean(nets)
    assert row["median_net_pnl"] == statistics.median(nets)
    assert row["sd_net_pnl"] == pytest.approx(statistics.stdev(nets))
    assert row["share_of_net_pnl"] == pytest.approx(sum(nets) / sum(NETS))
    assert row["win_rate"] == 4 / 5
    assert row["worst_day"] == -100
    assert row["best_day"] == 600
    assert row["max_drawdown"] == 100
    assert row["mean_dte"] == statistics.mean([0, 1, 1, 0, 1])
    returns = [net / CAPITAL for net in nets]
    expected = statistics.mean(returns) / statistics.stdev(returns) * SESSIONS**0.5
    assert row["sharpe"] == pytest.approx(expected, rel=1e-12)


def test_a_flat_day_counts_in_its_regime_and_not_as_traded():
    row = row_for(compute(labelled_view(), NONE, {}), "down")
    assert row["days"] == 3
    assert row["days_traded"] == 2
    assert row["pi"] == 2 / 3


def test_a_day_with_no_label_is_in_no_regime_and_is_counted_apart():
    output = compute(labelled_view(), NONE, {})
    rows = output.tables["conditional"].to_pylist()
    assert sum(row["days"] for row in rows) == 9
    params = output.items["conditional.regimes"]["params"]
    assert params["labelled_days"] == {"trend": 9}


def test_a_regime_of_one_day_has_no_spread_and_does_not_fail():
    row = row_for(compute(labelled_view(), NONE, {}), "flat")
    assert row["days"] == 1
    assert row["sd_net_pnl"] is None
    assert row["sharpe"] is None


def test_transitions_count_consecutive_labelled_days_and_skip_a_gap():
    rows = transition_rows("trend", MARKS)
    found = {(row["from_label"], row["to_label"]): row for row in rows}
    assert found[("up", "up")]["count"] == 2
    assert found[("up", "down")]["count"] == 1
    assert found[("up", "flat")]["count"] == 1
    assert found[("up", "up")]["share"] == 0.5
    assert found[("down", "down")]["count"] == 2
    assert found[("down", "up")]["share"] == pytest.approx(1 / 3)
    assert ("flat", "up") not in found


def test_a_mean_duration_is_the_mean_run_of_each_label():
    assert mean_durations(MARKS) == {"down": 3.0, "flat": 1.0, "up": 2.0 - 1 / 3}


def test_a_label_table_per_regime_and_a_figure_each():
    when = session_dates(4)
    rows = [
        day_row(day, 100 + index, regime_labels=[("trend", "up"), ("gap", "flat")])
        for index, day in enumerate(when)
    ]
    output = compute(view_of(rows), NONE, {})
    assert set(output.figures) == {"conditional_gap", "conditional_trend"}
    spec = figure_spec(output.figures["conditional_trend"])
    assert spec["data"][0]["text"] == ["4 days"]
    assert spec["data"][0]["y"] == [1.015]


def test_the_fixture_view_s_stored_labels_are_read(folder):
    output = compute(read_view(folder), NONE, {})
    labels = {
        (row["regime"], row["label"])
        for row in output.tables["conditional"].to_pylist()
    }
    assert labels == {("trend", "up"), ("vix_bucket", "mid")}
    assert output.items["conditional.regimes"]["value"] == 2


def test_no_labels_or_an_unknown_day_is_null_with_its_reason():
    when = session_dates(2)
    bare = compute(view_of([day_row(when[0], 5)]), NONE, {})
    assert bare.items["conditional.regimes"]["value"] is None
    assert (
        bare.items["conditional.regimes"]["params"]["reason"]
        == "no day has a rule label"
    )
    unknown = view_of(
        [
            day_row(when[0], 5, regime_labels=[("trend", "up")]),
            day_row(when[1], None, net_pnl=None),
        ]
    )
    reason = compute(unknown, NONE, {}).items["conditional.regimes"]["params"]["reason"]
    assert reason == "a day of unknown P&L"
