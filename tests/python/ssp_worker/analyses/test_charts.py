from dataclasses import replace
from datetime import date

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, table_of, trade_row, view_of
from scipy import stats

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.charts import (
    compute,
    cost_lines,
    dte_bucket,
)
from ssp_worker.analyses.charts_breakdowns import time_bucket
from ssp_worker.figures.calendar import monthly_totals, week_start
from ssp_worker.inputs import read_view
from ssp_worker.position_inputs import POSITIONS
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
ENTRY_0915_IST = 1_767_584_700_000


def specs(output):
    return {name: figure_spec(figure) for name, figure in output.figures.items()}


def test_every_figure_of_the_fixture_view_validates(folder):
    output = compute(read_view(folder), NONE, {})
    assert set(specs(output)) == {
        "charts_equity",
        "charts_equity_percent",
        "charts_underwater",
        "charts_calendar",
        "charts_monthly",
        "charts_costs",
        "charts_mae_mfe_credit",
        "charts_time_of_day_mean",
        "charts_leg_mean",
        "charts_dte_weekday",
    }
    assert output.items["charts.days"]["value"] == 8


def test_the_equity_is_in_rupees_and_starts_from_the_first_day():
    spec = figure_spec(
        compute(daily_view([100, -300, 50]), NONE, {}).figures["charts_equity"]
    )
    assert spec["data"][0]["y"] == [1.0, -2.0, -1.5]


def test_the_underwater_curve_measures_from_a_peak_of_at_least_zero():
    output = compute(daily_view([-100, 300, -50, 20]), NONE, {})
    spec = figure_spec(output.figures["charts_underwater"])
    assert spec["data"][0]["y"] == pytest.approx([-1.0, 0.0, -0.5, -0.3])


def test_percent_of_capital_is_drawn_only_when_capital_is_set():
    assert "charts_equity_percent" not in compute(daily_view([100]), NONE, {}).figures
    output = compute(daily_view([1_000, 1_000], capital=100_000), NONE, {})
    spec = figure_spec(output.figures["charts_equity_percent"])
    assert spec["data"][0]["y"] == pytest.approx([1.0, 2.0])


def test_the_waterfall_reconciles_the_decision_prices_to_net_on_the_fixture(folder):
    found = cost_lines(read_view(folder))
    at_decision = found["gross"] + found["spread"]
    assert (
        at_decision - found["spread"] - found["slippage"] - found["charges"]
        == (found["net"])
    )
    assert found["net"] == 1_067_500


def test_the_waterfall_draws_the_spread_slippage_as_its_own_fall(folder):
    found = cost_lines(read_view(folder))
    spec = figure_spec(compute(read_view(folder), NONE, {}).figures["charts_costs"])
    trace = spec["data"][0]
    assert trace["x"] == [
        "at the decision prices",
        "spread slippage",
        "slippage %",
        "charges",
        "net",
    ]
    assert trace["measure"] == ["absolute", "relative", "relative", "relative", "total"]
    assert trace["y"][0] == pytest.approx((found["gross"] + found["spread"]) / 100)
    assert trace["y"][1] == pytest.approx(-found["spread"] / 100)
    assert sum(trace["y"][:4]) == pytest.approx(trace["y"][4])


def test_a_removed_or_gap_day_adds_nothing_to_the_costs():
    when = session_dates(3)
    rows = [
        day_row(when[0], 100, charges=10, gross_pnl=110, spread_slippage=7),
        day_row(when[1], 900, charges=90, gross_pnl=990, kept=False, removed_by="vix"),
        day_row(
            when[2], None, status="no_data", net_pnl=None, gross_pnl=None, kept=False
        ),
    ]
    found = cost_lines(view_of(rows))
    assert found == {
        "gross": 110,
        "spread": 7,
        "slippage": 0,
        "charges": 10,
        "net": 100,
    }


def test_an_unknown_spread_slippage_starts_the_waterfall_at_the_fills_saying_so():
    when = session_dates(2)
    rows = [
        day_row(when[0], 100, gross_pnl=110, charges=10, spread_slippage=None),
        day_row(when[1], 50, gross_pnl=60, charges=10),
    ]
    assert cost_lines(view_of(rows))["spread"] is None
    spec = figure_spec(compute(view_of(rows), NONE, {}).figures["charts_costs"])
    assert spec["data"][0]["x"] == ["at the fills", "slippage %", "charges", "net"]
    assert "spread slippage unknown on 1 of 2 days" in spec["layout"]["title"]["text"]


def test_a_day_of_unknown_cost_draws_no_waterfall():
    when = session_dates(2)
    rows = [day_row(when[0], 100), day_row(when[1], 50, charges=None)]
    assert "charts_costs" not in compute(view_of(rows), NONE, {}).figures


@pytest.mark.parametrize(
    ("dte", "bucket"), [(0, "0"), (6, "6"), (6.0, "6"), (7, "7+"), (30, "7+")]
)
def test_the_dte_buckets_are_the_plan_s(dte, bucket):
    assert dte_bucket(dte) == bucket


def test_an_entry_falls_in_its_fifteen_minutes_of_ist():
    assert time_bucket(ENTRY_0915_IST) == "09:15"
    assert time_bucket(ENTRY_0915_IST + 14 * 60_000) == "09:15"
    assert time_bucket(ENTRY_0915_IST + 15 * 60_000) == "09:30"


def trades_view():
    when = session_dates(3)
    trades = [
        trade_row(when[0], 100, trade_id=1, dte=0, leg=1, entry_ts=ENTRY_0915_IST),
        trade_row(when[0], -40, trade_id=2, dte=0, leg=2, entry_ts=ENTRY_0915_IST + 1),
        trade_row(
            when[1], 60, trade_id=3, dte=9, leg=1, entry_ts=ENTRY_0915_IST + 86_400_000
        ),
    ]
    rows = [day_row(when[0], 60, trades=2), day_row(when[1], 60), day_row(when[2], 0)]
    return view_of(rows, trades)


def test_each_breakdown_counts_and_means_its_p_and_l_with_an_interval():
    rows = compute(trades_view(), NONE, {}).tables["charts_breakdowns"].to_pylist()
    found = {(row["breakdown"], row["bucket"]): row for row in rows}
    two = found[("leg", "2")]
    assert (two["net_pnl"], two["count"], two["days"]) == (160, 2, 2)
    assert two["counted"] == "legs"
    assert two["mean_net_pnl"] == 80
    half = stats.t.ppf(0.975, 1) * np.std([100, 60], ddof=1) / np.sqrt(2)
    assert (two["ci_low"], two["ci_high"]) == pytest.approx((80 - half, 80 + half))
    three = found[("leg", "3")]
    assert (three["mean_net_pnl"], three["ci_low"], three["ci_high"]) == (
        -40,
        None,
        None,
    )
    assert found[("time_of_day", "09:15")]["count"] == 3
    for name in ("leg", "time_of_day"):
        total = sum(row["net_pnl"] for row in rows if row["breakdown"] == name)
        assert total == 120


def test_the_time_of_day_counts_positions_and_the_leg_breakdown_legs():
    when = session_dates(2)
    legs = [
        trade_row(when[0], 300, trade_id=1, leg=0, entry_ts=ENTRY_0915_IST),
        trade_row(when[0], 100, trade_id=2, leg=1, entry_ts=ENTRY_0915_IST),
    ]
    position = {
        "position": 1,
        "book": 0,
        "legs": 2,
        "entry_ts": ENTRY_0915_IST,
        "exit_ts": ENTRY_0915_IST + 3_600_000,
        "entry_date": when[0],
        "dte": 1,
        "gross_pnl": 400,
        "spread_slippage": 0,
        "charges": 0,
        "pct_slippage": None,
        "net_pnl": 400 * 10**9,
        "mae": -1_000,
        "mfe": 1_000,
        "holding_seconds": 3600,
    }
    rows = [day_row(when[0], 400, trades=2), day_row(when[1], 0)]
    view = replace(view_of(rows, legs), positions=table_of([position], POSITIONS))
    found = compute(view, NONE, {}).tables["charts_breakdowns"].to_pylist()
    by_time = [row for row in found if row["breakdown"] == "time_of_day"]
    assert [(row["count"], row["counted"], row["mean_net_pnl"]) for row in by_time] == [
        (1, "positions", 400)
    ]
    assert {row["counted"] for row in found if row["breakdown"] == "leg"} == {"legs"}


def test_the_dte_and_weekday_breakdowns_are_left_to_the_breakdown_route():
    output = compute(trades_view(), NONE, {})
    kinds = {row["breakdown"] for row in output.tables["charts_breakdowns"].to_pylist()}
    assert kinds == {"leg", "time_of_day"}
    assert not {"charts_dte", "charts_weekday"} & set(output.figures)


def test_a_bar_is_the_mean_with_its_interval_and_says_what_it_rests_on():
    spec = figure_spec(compute(trades_view(), NONE, {}).figures["charts_leg_mean"])
    trace = spec["data"][0]
    assert trace["text"][0] == "2 legs, 2 days"
    assert trace["y"][0] == 0.8
    half = stats.t.ppf(0.975, 1) * np.std([1.0, 0.6], ddof=1) / np.sqrt(2)
    assert trace["error_y"]["array"][0] == pytest.approx(half)
    assert trace["error_y"]["arrayminus"][1] is None


def test_the_dte_weekday_cells_hold_their_p_and_l_and_count():
    spec = figure_spec(compute(trades_view(), NONE, {}).figures["charts_dte_weekday"])
    trace = spec["data"][0]
    assert trace["x"] == ["Mon", "Tue"]
    assert trace["z"][0][0] == 0.6
    assert trace["text"][0][0] == "2 trades"
    assert trace["z"][7][1] == 0.6
    assert trace["z"][1][0] is None


def test_mae_and_mfe_split_winners_from_losers():
    figure = compute(trades_view(), NONE, {}).figures["charts_mae_mfe_credit"]
    winners, losers = figure_spec(figure)["data"]
    assert (winners["name"], losers["name"]) == ("winners", "losers")
    assert len(winners["x"]) == 2 and len(losers["x"]) == 1
    assert winners["x"][0] == -100 * 1_000 / 650_000


def test_a_week_starts_on_monday_and_a_month_sums_its_days():
    assert week_start(date(2026, 1, 8)) == date(2026, 1, 5)
    days = [date(2026, 1, 30), date(2026, 2, 2), date(2026, 2, 3)]
    assert monthly_totals(days, [1.0, 2.0, 3.0]) == {(2026, 1): 1.0, (2026, 2): 5.0}


def test_the_calendar_puts_each_day_in_its_week_and_weekday():
    when = session_dates(6)
    output = compute(daily_view([100, 200, 300, 400, 500, 600]), NONE, {})
    trace = figure_spec(output.figures["charts_calendar"])["data"][0]
    assert trace["x"] == [when[0].isoformat(), when[5].isoformat()]
    assert trace["y"] == ["Mon", "Tue", "Wed", "Thu", "Fri"]
    assert trace["z"][0] == [1.0, 6.0]
    assert trace["z"][1] == [2.0, None]


def test_no_trades_still_draws_the_day_figures():
    output = compute(daily_view([0, 0]), NONE, {})
    assert "charts_equity" in output.figures
    assert "charts_mae_mfe_credit" not in output.figures
    assert output.tables == {}


def test_no_days_or_an_unknown_day_draws_nothing_and_says_why():
    assert compute(view_of([]), NONE, {}).items["charts.days"]["params"]["reason"] == (
        "no session day"
    )
    when = session_dates(2)
    rows = [day_row(when[0], 5), day_row(when[1], None, net_pnl=None)]
    output = compute(view_of(rows), NONE, {})
    assert output.items["charts.days"]["params"]["reason"] == "a day of unknown P&L"
    assert output.figures == {}


def test_every_bucket_axis_prints_its_buckets_as_labels_never_as_numbers():
    figures = compute(trades_view(), NONE, {}).figures
    for name in ("charts_leg_mean", "charts_time_of_day_mean"):
        assert figure_spec(figures[name])["layout"]["xaxis"].get("type") == "category"
    layout = figure_spec(figures["charts_dte_weekday"])["layout"]
    assert layout["yaxis"].get("type") == "category"
    monthly = figure_spec(figures["charts_monthly"])["layout"]
    assert monthly["yaxis"].get("type") == "category"


def equity_legs_view():
    when = session_dates(3)
    trades = [
        trade_row(when[0], 100, trade_id=1, dte=2),
        trade_row(
            when[0], 50, trade_id=2, expiry=None, dte=None, option_type=None, leg=2
        ),
        trade_row(when[1], -30, trade_id=3, expiry=None, dte=None, option_type=None),
    ]
    rows = [day_row(when[0], 150, trades=2), day_row(when[1], -30), day_row(when[2], 0)]
    return view_of(rows, trades)


def test_a_leg_with_no_expiry_still_gets_every_chart():
    output = compute(equity_legs_view(), NONE, {})
    assert set(specs(output)) >= {
        "charts_equity",
        "charts_underwater",
        "charts_calendar",
        "charts_monthly",
        "charts_costs",
        "charts_leg_mean",
        "charts_dte_weekday",
    }


def test_the_dte_weekday_grid_gives_an_unknown_dte_its_own_row():
    spec = figure_spec(
        compute(equity_legs_view(), NONE, {}).figures["charts_dte_weekday"]
    )
    trace = spec["data"][0]
    assert trace["y"][-1] == "unknown"
    assert trace["z"][-1] == [0.5, -0.3]
    assert trace["text"][-1] == ["1 trades", "1 trades"]
    assert trace["z"][2] == [1.0, None]
