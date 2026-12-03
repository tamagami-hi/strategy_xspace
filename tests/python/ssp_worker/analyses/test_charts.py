from datetime import date

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, trade_row, view_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.charts import (
    compute,
    cost_lines,
    dte_bucket,
    time_bucket,
)
from ssp_worker.figures.calendar import monthly_totals, week_start
from ssp_worker.inputs import read_view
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
        "charts_mae_mfe",
        "charts_dte",
        "charts_weekday",
        "charts_time_of_day",
        "charts_leg",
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


def test_the_waterfall_reconciles_gross_to_net_on_the_fixture(folder):
    found = cost_lines(read_view(folder))
    assert found["gross"] - found["slippage"] - found["charges"] == found["net"]
    assert found["net"] == 1_067_500


def test_the_waterfall_draws_costs_as_falls_and_net_as_the_total(folder):
    spec = figure_spec(compute(read_view(folder), NONE, {}).figures["charts_costs"])
    trace = spec["data"][0]
    assert trace["measure"] == ["absolute", "relative", "relative", "total"]
    assert trace["y"][1] < 0 and trace["y"][2] < 0
    assert trace["y"][0] + trace["y"][1] + trace["y"][2] == pytest.approx(trace["y"][3])


def test_a_removed_or_gap_day_adds_nothing_to_the_costs():
    when = session_dates(3)
    rows = [
        day_row(when[0], 100, charges=10, gross_pnl=110),
        day_row(when[1], 900, charges=90, gross_pnl=990, kept=False, removed_by="vix"),
        day_row(
            when[2], None, status="no_data", net_pnl=None, gross_pnl=None, kept=False
        ),
    ]
    found = cost_lines(view_of(rows))
    assert found == {"gross": 110, "slippage": 0, "charges": 10, "net": 100}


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


def test_each_breakdown_counts_its_trades_and_days_and_sums_its_p_and_l():
    rows = compute(trades_view(), NONE, {}).tables["charts_breakdowns"].to_pylist()
    found = {(row["breakdown"], row["bucket"]): row for row in rows}
    assert found[("dte", "0")]["trades"] == 2
    assert found[("dte", "0")]["days"] == 1
    assert found[("dte", "0")]["net_pnl"] == 60
    assert found[("dte", "7+")]["net_pnl"] == 60
    assert found[("leg", "2")]["net_pnl"] == 160
    assert found[("leg", "3")]["net_pnl"] == -40
    assert found[("weekday", "Mon")]["trades"] == 2
    assert found[("time_of_day", "09:15")]["trades"] == 3
    for name in ("dte", "weekday", "leg", "time_of_day"):
        total = sum(row["net_pnl"] for row in rows if row["breakdown"] == name)
        assert total == 120


def test_a_bar_says_how_many_trades_and_days_it_rests_on():
    spec = figure_spec(compute(trades_view(), NONE, {}).figures["charts_dte"])
    assert spec["data"][0]["text"][0] == "2 trades, 1 days"
    assert spec["data"][0]["y"][0] == 0.6


def test_the_dte_weekday_cells_hold_their_p_and_l_and_count():
    spec = figure_spec(compute(trades_view(), NONE, {}).figures["charts_dte_weekday"])
    trace = spec["data"][0]
    assert trace["x"] == ["Mon", "Tue"]
    assert trace["z"][0][0] == 0.6
    assert trace["text"][0][0] == "2 trades"
    assert trace["z"][7][1] == 0.6
    assert trace["z"][1][0] is None


def test_mae_and_mfe_split_winners_from_losers():
    spec = figure_spec(compute(trades_view(), NONE, {}).figures["charts_mae_mfe"])
    winners, losers = spec["data"]
    assert (winners["name"], losers["name"]) == ("winners", "losers")
    assert len(winners["x"]) == 2 and len(losers["x"]) == 1
    assert winners["x"][0] == -10.0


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
    assert "charts_mae_mfe" not in output.figures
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
    for name in ("charts_dte", "charts_leg", "charts_weekday", "charts_time_of_day"):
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


def test_a_leg_with_no_expiry_is_drawn_under_an_unknown_dte():
    output = compute(equity_legs_view(), NONE, {})
    rows = output.tables["charts_breakdowns"].to_pylist()
    found = {(row["breakdown"], row["bucket"]): row for row in rows}
    assert found[("dte", "unknown")]["trades"] == 2
    assert found[("dte", "unknown")]["net_pnl"] == 20
    assert found[("dte", "2")]["net_pnl"] == 100
    assert set(specs(output)) >= {
        "charts_equity",
        "charts_underwater",
        "charts_calendar",
        "charts_monthly",
        "charts_costs",
        "charts_dte",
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
