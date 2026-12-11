import statistics

import numpy as np
import pytest
from scipy import stats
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


def test_each_cell_has_its_days_and_a_95_percent_interval_on_its_mean():
    row = row_for(compute(labelled_view(), NONE, {}), "up")
    nets = [300, -100, 150, 600, 100]
    half = stats.t.ppf(0.975, 4) * statistics.stdev(nets) / 5**0.5
    mean = statistics.mean(nets)
    assert row["days"] == 5
    assert (row["ci_low"], row["ci_high"]) == pytest.approx((mean - half, mean + half))
    flat = row_for(compute(labelled_view(), NONE, {}), "flat")
    assert (flat["ci_low"], flat["ci_high"]) == (None, None)


def test_a_regime_s_bars_carry_their_intervals():
    output = compute(labelled_view(), NONE, {})
    bars = figure_spec(output.figures["conditional_trend"])["data"][0]
    up = row_for(output, "up")
    assert bars["x"] == ["down", "flat", "up"]
    assert bars["error_y"]["array"][2] == pytest.approx(
        (up["ci_high"] - up["mean_net_pnl"]) / 100
    )
    assert bars["error_y"]["array"][1] is None
    assert bars["text"][2] == "5 days"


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


def test_no_labels_is_null_with_its_reason():
    bare = compute(view_of([day_row(session_dates(1)[0], 5)]), NONE, {})
    assert bare.items["conditional.regimes"]["value"] is None
    assert (
        bare.items["conditional.regimes"]["params"]["reason"]
        == "no day has a rule label"
    )


def test_no_labels_past_an_unknown_day_still_says_there_are_no_labels():
    when = session_dates(2)
    view = view_of([day_row(when[0], 5), day_row(when[1], 5, net_pnl=None)])
    found = compute(view, NONE, {}).items["conditional.regimes"]
    assert found["params"]["reason"] == "no day has a rule label"


def view_with_an_unknown_day(place):
    when = session_dates(len(NETS))
    rows = [
        day_row(
            day,
            net,
            net_pnl=None if index == place else net,
            regime_labels=[] if mark is None else [("trend", mark)],
        )
        for index, (day, net, mark) in enumerate(zip(when, NETS, MARKS))
    ]
    return view_of(rows, capital=CAPITAL, sessions=SESSIONS)


def test_an_unknown_day_blanks_its_own_label_s_p_and_l_alone():
    output = compute(view_with_an_unknown_day(0), NONE, {})
    item = output.items["conditional.regimes"]
    assert item["value"] == 1
    assert item["params"]["labelled_days"] == {"trend": 9}
    assert item["params"]["reading"] == (
        "days of unknown P&L: 1 of 10; a label that holds one shows no P&L, and no "
        "label's share of the total is known"
    )
    up, down = row_for(output, "up"), row_for(output, "down")
    assert up["days"] == 5
    assert up["days_traded"] == 5
    assert (up["net_pnl"], up["mean_net_pnl"], up["max_drawdown"]) == (None,) * 3
    assert down["net_pnl"] == -200
    assert down["share_of_net_pnl"] is None
    assert output.tables["conditional_transitions"].num_rows > 0


def view_with_an_unknown_trade(place):
    when = session_dates(len(NETS))
    rows = [
        day_row(day, net, regime_labels=[] if mark is None else [("trend", mark)])
        for day, net, mark in zip(when, NETS, MARKS)
    ]
    trades = [
        trade_row(day, net, trade_id=index + 1)
        | ({"net_pnl": None} if index == place else {})
        for index, (day, net) in enumerate(zip(when, NETS))
        if net
    ]
    return view_of(rows, trades, capital=CAPITAL, sessions=SESSIONS)


def test_a_label_s_win_rate_needs_its_own_trades_alone():
    output = compute(view_with_an_unknown_trade(0), NONE, {})
    up, down = row_for(output, "up"), row_for(output, "down")
    assert (up["trades"], up["win_rate"], up["avg_win"]) == (5, None, None)
    assert up["net_pnl"] == 1050
    assert down["win_rate"] == 1 / 2
    assert (down["avg_win"], down["avg_loss"]) == (200, -400)
    assert down["profit_factor"] == 1 / 2


def test_a_regime_s_bars_stand_in_its_own_order_under_its_name():
    when = session_dates(3)
    rows = [
        day_row(day, 5, regime_labels=[("vix_bucket", label)])
        for day, label in zip(when, ("high", "low", "mid"))
    ]
    output = compute(view_of(rows), NONE, {})
    spec = figure_spec(output.figures["conditional_vix_bucket"])
    assert spec["data"][0]["x"] == ["low", "mid", "high"]
    assert spec["layout"]["xaxis"]["title"]["text"] == "India VIX band"
    later = [day_row(day, 5, regime_labels=[("later_rule", "b")]) for day in when]
    spec = figure_spec(
        compute(view_of(later), NONE, {}).figures["conditional_later_rule"]
    )
    assert spec["layout"]["xaxis"]["title"]["text"] == "later rule"


def test_an_unknown_mean_is_a_gap_in_the_bars_and_never_a_zero():
    output = compute(view_with_an_unknown_day(0), NONE, {})
    bars = figure_spec(output.figures["conditional_trend"])["data"][0]
    assert bars["x"] == ["down", "flat", "up"]
    assert bars["y"][2] is None
    assert bars["y"][0] == pytest.approx(-200 / 3 / 100)


def test_with_every_mean_unknown_no_bar_is_drawn():
    when = session_dates(2)
    rows = [day_row(day, 5, net_pnl=None, regime_labels=[("g", "up")]) for day in when]
    output = compute(view_of(rows), NONE, {})
    assert output.items["conditional.regimes"]["value"] == 1
    assert output.figures == {}
    assert output.tables["conditional"].num_rows == 1
