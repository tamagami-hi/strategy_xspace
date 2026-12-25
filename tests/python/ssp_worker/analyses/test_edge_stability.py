import math
from dataclasses import replace

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, table_of, trade_row, view_of

from ssp_worker.analyses import ANALYSES, FULL
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.edge_stability import (
    CALMAR_20,
    CALMAR_60,
    MEAN_20,
    NAME,
    POSITIONS,
    RATIOS,
    SHARPE_20,
    SHARPE_60,
    compute,
)
from ssp_worker.headline import drawdowns
from ssp_worker.inputs import VIEW_TRADES
from ssp_worker.mean_interval import day_interval
from ssp_worker.position_inputs import POSITIONS as POSITION_COLUMNS
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
NANO = 10**9
CAPITAL = 5_000_000
SESSIONS = 248.0
RATE = [{"id": 1, "effective_from": "2025-01-01", "rate_ppb": 55_000_000}]


def nets_of(count, seed=3):
    rng = np.random.default_rng(seed)
    return [int(value) for value in rng.normal(400, 3_000, count).round()]


def viewed(nets, **record):
    record = {"capital": CAPITAL, "sessions": SESSIONS} | record
    return daily_view(nets, **record)


def two_legs_a_day(nets):
    when = session_dates(len(nets))
    rows = [day_row(day, net) for day, net in zip(when, nets)]
    trades = []
    for index, (day, net) in enumerate(zip(when, nets)):
        first = net // 2
        trades.append(trade_row(day, first, trade_id=2 * index + 1, leg=0))
        trades.append(trade_row(day, net - first, trade_id=2 * index + 2, leg=1))
    return view_of(rows, trades, capital=CAPITAL, sessions=SESSIONS), trades


def rolling_sharpe(values, window, rate=0.0):
    found = []
    for end in range(window, len(values) + 1):
        excess = np.asarray(values[end - window : end], dtype=float) / CAPITAL
        excess -= rate / SESSIONS
        found.append(excess.mean() / excess.std(ddof=1) * math.sqrt(SESSIONS))
    return found


def rolling_calmar(values, window):
    found = []
    for end in range(window, len(values) + 1):
        part = np.asarray([values[end - window : end]], dtype=float)
        deepest, _ = drawdowns(part)
        found.append(SESSIONS * part.mean() / deepest[0])
    return found


def test_it_runs_in_every_full_analysis():
    assert NAME in FULL
    assert ANALYSES[NAME].tables == (POSITIONS, RATIOS)


def test_each_ratio_row_is_the_window_ending_on_its_session():
    nets = nets_of(70)
    rows = compute(viewed(nets), NONE, {}).tables[RATIOS].to_pylist()
    assert [row["date"] for row in rows] == session_dates(70)
    assert {row["sharpe_20"] for row in rows[:19]} == {None}
    assert {row["calmar_60"] for row in rows[:59]} == {None}
    for window in (20, 60):
        sharpe = [row[f"sharpe_{window}"] for row in rows[window - 1 :]]
        calmar = [row[f"calmar_{window}"] for row in rows[window - 1 :]]
        assert sharpe == pytest.approx(rolling_sharpe(nets, window), rel=1e-9)
        assert calmar == pytest.approx(rolling_calmar(nets, window), rel=1e-9)


def test_the_last_window_is_each_ratio_s_item():
    nets = nets_of(70)
    items = compute(viewed(nets), NONE, {}).items
    assert items[SHARPE_20]["value"] == pytest.approx(rolling_sharpe(nets, 20)[-1])
    assert items[SHARPE_60]["value"] == pytest.approx(rolling_sharpe(nets, 60)[-1])
    assert items[CALMAR_20]["value"] == pytest.approx(rolling_calmar(nets, 20)[-1])
    assert items[CALMAR_60]["value"] == pytest.approx(rolling_calmar(nets, 60)[-1])
    for name in (SHARPE_20, SHARPE_60, CALMAR_20, CALMAR_60):
        assert items[name]["unit"] == "annualised"
    assert (items[SHARPE_20]["n"], items[CALMAR_60]["n"]) == (20, 60)


def test_the_rolling_sharpe_takes_the_rate_off_as_the_run_s_sharpe_does():
    nets = nets_of(30)
    items = compute(viewed(nets, rates=RATE), NONE, {}).items
    expected = rolling_sharpe(nets, 20, 0.055)[-1]
    assert items[SHARPE_20]["value"] == pytest.approx(expected, rel=1e-9)
    assert items[SHARPE_20]["params"]["rate_deducted"] is True


def test_fewer_sessions_than_a_window_leave_it_unknown_and_say_so():
    output = compute(viewed(nets_of(30)), NONE, {})
    for name in (SHARPE_60, CALMAR_60):
        assert output.items[name]["value"] is None
        assert output.items[name]["params"]["reason"] == "fewer than 60 sessions"
    assert {row["sharpe_60"] for row in output.tables[RATIOS].to_pylist()} == {None}
    assert output.items[SHARPE_20]["value"] is not None


def test_fewer_sessions_than_the_shortest_window_write_no_table():
    output = compute(viewed(nets_of(19)), NONE, {})
    assert output.tables == {} and output.figures == {}
    for name in (MEAN_20, SHARPE_20, CALMAR_20):
        assert output.items[name]["params"]["reason"] == "fewer than 20 sessions"


def test_without_capital_the_sharpe_needs_it_and_the_calmar_does_not():
    output = compute(daily_view(nets_of(30), sessions=SESSIONS), NONE, {})
    assert output.items[SHARPE_20]["needs"] == "capital"
    assert output.items[CALMAR_20]["value"] is not None
    assert f"{NAME}_sharpe" not in output.figures
    assert f"{NAME}_calmar" in output.figures


def test_without_sessions_per_year_neither_ratio_is_known():
    items = compute(viewed(nets_of(30), sessions=None), NONE, {}).items
    for name in (SHARPE_20, CALMAR_20):
        assert items[name]["value"] is None
        assert items[name]["params"]["reason"] == "the run has no sessions per year"


def test_a_window_that_never_fell_has_no_calmar_and_says_why():
    nets = nets_of(10) + [100] * 20
    items = compute(viewed(nets), NONE, {}).items
    assert items[CALMAR_20]["value"] is None
    assert (
        items[CALMAR_20]["params"]["reason"] == "the equity never fell below its peak"
    )


def test_a_flat_window_has_no_sharpe_and_says_why():
    items = compute(viewed(nets_of(10) + [0] * 20), NONE, {}).items
    assert items[SHARPE_20]["value"] is None
    assert items[SHARPE_20]["params"]["reason"] == "the days do not vary"


def test_the_mean_per_leg_is_rolling_and_expanding_with_its_day_interval():
    nets = nets_of(45)
    view, trades = two_legs_a_day(nets)
    output = compute(view, NONE, {})
    rows = output.tables[POSITIONS].to_pylist()
    values = [trade["net_pnl"] / NANO for trade in trades]
    days = [trade["entry_date"] for trade in trades]
    assert {row["rolling_mean"] for row in rows[:19]} == {None}
    for end in (19, 30, 44):
        low = 2 * (end - 19)
        mean, lower, upper = day_interval(
            values[low : 2 * end + 2], days[low : 2 * end + 2]
        )
        row = rows[end]
        assert row["rolling_positions"] == 40
        assert [row["rolling_mean"], row["rolling_low"], row["rolling_high"]] == (
            pytest.approx([mean, lower, upper], rel=1e-12)
        )
        whole = day_interval(values[: 2 * end + 2], days[: 2 * end + 2])
        assert row["expanding_positions"] == 2 * end + 2
        assert [row["expanding_mean"], row["expanding_low"], row["expanding_high"]] == (
            pytest.approx(list(whole), rel=1e-12)
        )
    found = output.items[MEAN_20]
    assert found["value"] == pytest.approx(rows[-1]["rolling_mean"])
    assert found["ci"] == pytest.approx(
        [rows[-1]["rolling_low"], rows[-1]["rolling_high"]]
    )
    assert (found["n"], found["unit"]) == (40, "paise per leg")
    assert found["params"]["counted"] == "legs"


def held_over(nets, entered, exited):
    when = session_dates(len(nets))
    rows = [day_row(day, net) for day, net in zip(when, nets)]
    trades = [
        trade_row(day, net, trade_id=i + 1)
        for i, (day, net) in enumerate(zip(when, nets))
    ]
    start = trades[entered]["entry_ts"]
    end = trade_row(when[exited], 0)["entry_ts"] + 3_600_000
    trades[entered] |= {"exit_ts": end, "holding_seconds": (end - start) // 1000}
    return view_of(rows, trades, capital=CAPITAL, sessions=SESSIONS)


def test_a_position_held_overnight_counts_in_the_window_of_its_exit_day():
    nets = nets_of(25)
    rows = compute(held_over(nets, 5, 8), NONE, {}).tables[POSITIONS].to_pylist()
    assert [row["expanding_positions"] for row in rows[4:10]] == [5, 5, 6, 7, 9, 10]
    assert rows[7]["expanding_mean"] == pytest.approx(
        np.mean(nets[:5] + nets[6:8]), rel=1e-12
    )
    assert rows[24]["rolling_positions"] == 20


def test_a_position_closed_after_the_last_session_is_in_no_window_and_named():
    nets = nets_of(25)
    view = held_over(nets, 24, 24)
    trades = view.trades.to_pylist()
    trades[24] |= {"exit_ts": None, "holding_seconds": None}
    view = replace(view, trades=table_of(trades, VIEW_TRADES))
    output = compute(view, NONE, {})
    assert output.tables[POSITIONS].to_pylist()[24]["expanding_positions"] == 24
    found = output.items[MEAN_20]
    assert found["value"] == pytest.approx(np.mean(nets[5:24]), rel=1e-12)
    assert found["params"]["not_closed"] == "1 leg not closed by the last session"


def test_a_strategy_with_positions_counts_positions():
    nets = nets_of(25)
    view, _ = two_legs_a_day(nets)
    when = session_dates(25)
    rows = [
        {
            "position": index + 1,
            "book": 0,
            "legs": 2,
            "entry_ts": int(day.strftime("%s")) * 1000,
            "exit_ts": int(day.strftime("%s")) * 1000 + 3_600_000,
            "entry_date": day,
            "dte": 1,
            "gross_pnl": net,
            "spread_slippage": 0,
            "charges": 0,
            "pct_slippage": None,
            "net_pnl": net * NANO,
            "mae": -1_000,
            "mfe": 1_000,
            "holding_seconds": 3600,
        }
        for index, (day, net) in enumerate(zip(when, nets))
    ]
    view = replace(view, positions=table_of(rows, POSITION_COLUMNS))
    found = compute(view, NONE, {}).items[MEAN_20]
    assert found["value"] == pytest.approx(np.mean(nets[-20:]))
    assert (found["n"], found["unit"]) == (20, "paise per position")


def test_an_unknown_day_leaves_the_items_unknown_and_its_windows_null():
    when = session_dates(30)
    nets = nets_of(30)
    rows = [day_row(day, net) for day, net in zip(when, nets)]
    rows[3] = rows[3] | {"net_pnl": None, "charges": None}
    trades = [
        trade_row(day, net, trade_id=i + 1)
        for i, (day, net) in enumerate(zip(when, nets))
    ]
    trades[3] = trades[3] | {"net_pnl": None, "charges": None}
    view = view_of(rows, trades, capital=CAPITAL, sessions=SESSIONS)
    output = compute(view, NONE, {})
    for name in (MEAN_20, SHARPE_20, CALMAR_20):
        assert output.items[name]["value"] is None
        assert output.items[name]["params"]["reason"] == "a day of unknown P&L"
    ratios = output.tables[RATIOS].to_pylist()
    assert ratios[22]["sharpe_20"] is None
    assert ratios[23]["sharpe_20"] is not None


def test_the_days_stand_in_their_order_though_the_first_band_starts_late():
    view, _ = two_legs_a_day(nets_of(70))
    spec = figure_spec(compute(view, NONE, {}).figures[POSITIONS])
    days = [day.isoformat() for day in session_dates(70)]
    axis = spec["layout"]["xaxis"]
    assert spec["data"][0]["x"][0] > days[0]
    assert (axis["categoryorder"], list(axis["categoryarray"])) == ("array", days)


def test_every_figure_validates_with_the_interval_drawn():
    view, _ = two_legs_a_day(nets_of(70))
    output = compute(view, NONE, {})
    assert set(output.figures) == {POSITIONS, f"{NAME}_sharpe", f"{NAME}_calmar"}
    specs = {name: figure_spec(figure) for name, figure in output.figures.items()}
    names = [trace.get("name") for trace in specs[POSITIONS]["data"]]
    assert "each 20 days" in names and "every day so far" in names
    sharpe = {trace["name"] for trace in specs[f"{NAME}_sharpe"]["data"]}
    assert sharpe == {"each 20 days", "each 60 days"}
    titles = {name: spec["layout"]["title"]["text"] for name, spec in specs.items()}
    assert titles == {
        POSITIONS: "The average leg over each 20 days and over every day so far",
        f"{NAME}_sharpe": "The Sharpe ratio over each 20 and 60 days",
        f"{NAME}_calmar": "The Calmar ratio over each 20 and 60 days",
    }
