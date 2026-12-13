from dataclasses import replace
from datetime import date

import numpy as np
import pytest
from builders import table_of
from decision_views import at, positions_view, straddle
from scipy import stats

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import exits
from ssp_worker.analyses.decisions.exits_path import (
    BESIDE,
    NO_ENTRY_ROW,
    NO_EQUITY,
    NO_EXIT,
)
from ssp_worker.equity_inputs import EQUITY
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
DAYS = [date(2026, 10, 12), date(2026, 10, 13), date(2026, 10, 14)]
SECOND = 1_000


def point(ts, realised, unrealised, open_positions=2):
    return {
        "ts": ts,
        "date": None,
        "realised": realised,
        "unrealised": unrealised,
        "equity": realised + unrealised,
        "open_positions": open_positions,
    }


def curve(points):
    rows = [row | {"date": day} for day, row in points]
    return table_of(sorted(rows, key=lambda row: row["ts"]), EQUITY)


def day_points(day, realised, opens):
    entry, exit_ = at(day, 9, 20), at(day, 15, 0)
    return [
        (day, point(entry, realised, opens[0])),
        (day, point(entry + 30 * SECOND, realised, opens[1])),
        (day, point(entry + 59 * SECOND, realised, opens[2])),
        (day, point(entry + 179 * SECOND, realised, opens[3])),
        (day, point(exit_, realised + 5_000, 0, 0)),
    ]


def viewed(held, points):
    return replace(positions_view(held), equity=curve(points))


def path_of(output):
    return {row["minute"]: row for row in output.tables[exits.PATH_TABLE].to_pylist()}


def test_each_minute_takes_a_position_s_last_open_p_and_l_less_its_entry_s_realised():
    held = [straddle(DAYS[0], 1, 100), straddle(DAYS[1], 2, 100)]
    points = day_points(DAYS[0], 0, (-50, -100, -300, 900)) + day_points(
        DAYS[1], 5_000, (0, 100, 500, -100)
    )
    output = exits.compute(viewed(held, points), NONE, {})
    rows = path_of(output)
    assert sorted(rows) == [0, 2]
    assert rows[0]["mean_open_pnl"] == pytest.approx((-300 + 500) / 2)
    assert rows[2]["mean_open_pnl"] == pytest.approx((900 - 100) / 2)
    assert (rows[0]["positions"], rows[0]["days"]) == (2, 2)
    half = stats.t.ppf(0.975, 1) * 400.0
    assert rows[0]["high"] - rows[0]["mean_open_pnl"] == pytest.approx(half)
    found = output.items[exits.PATH]
    assert (found["value"], found["n"], found["unit"]) == (2, 2, "positions")
    assert found["params"]["left_out"] == {}


def test_a_minute_with_no_row_is_left_out_never_carried():
    held = [straddle(DAYS[0], 1, 100), straddle(DAYS[1], 2, 100)]
    later = [(DAYS[1], point(at(DAYS[1], 9, 20) + 61 * SECOND, 5_000, 40))]
    points = day_points(DAYS[0], 0, (0, 0, -300, 900))
    points += [(DAYS[1], point(at(DAYS[1], 9, 20), 5_000, 0))] + later
    rows = path_of(exits.compute(viewed(held, points), NONE, {}))
    assert (rows[1]["positions"], rows[1]["mean_open_pnl"]) == (1, 40.0)
    assert rows[2]["positions"] == 1


def test_the_rows_from_the_exit_on_are_not_its_path():
    held = [straddle(DAYS[0], 1, 100)]
    rows = path_of(
        exits.compute(viewed(held, day_points(DAYS[0], 0, (1,) * 4)), NONE, {})
    )
    assert max(rows) == 2


def test_positions_open_together_are_left_out_and_counted():
    first = straddle(DAYS[0], 1, 100)
    second = straddle(DAYS[0], 2, 100, hour=10)
    third = straddle(DAYS[1], 3, 100)
    fourth = (third[0], third[1] | {"position": 4, "entry_ts": at(DAYS[2], 9, 20)})
    fourth = (fourth[0], fourth[1] | {"exit_ts": None, "entry_date": DAYS[2]})
    points = day_points(DAYS[1], 0, (1, 2, 3, 4))
    found = exits.compute(viewed([first, second, third, fourth], points), NONE, {})
    params = found.items[exits.PATH]["params"]
    assert params["left_out"] == {BESIDE: 2, NO_EXIT: 1}
    assert found.items[exits.PATH]["value"] == 1


def test_a_position_with_no_row_at_its_entry_second_is_left_out():
    held = [straddle(DAYS[0], 1, 100)]
    points = [(DAYS[0], point(at(DAYS[0], 9, 21), 0, 10))]
    found = exits.compute(viewed(held, points), NONE, {}).items[exits.PATH]
    assert found["value"] is None
    assert found["params"]["left_out"] == {NO_ENTRY_ROW: 1}
    assert "reason" in found["params"]


def test_without_the_equity_curve_the_path_is_unknown_and_says_why():
    found = exits.compute(positions_view([straddle(DAYS[0], 1, 100)]), NONE, {})
    assert found.items[exits.PATH]["value"] is None
    assert found.items[exits.PATH]["params"]["reason"] == NO_EQUITY
    assert found.tables[exits.PATH_TABLE].num_rows == 0
    assert exits.PATH_FIGURE not in found.figures


def test_the_path_is_drawn_with_its_interval():
    held = [straddle(DAYS[0], 1, 100), straddle(DAYS[1], 2, 100)]
    points = day_points(DAYS[0], 0, (1, 2, 3, 4)) + day_points(DAYS[1], 0, (5, 6, 7, 8))
    output = exits.compute(viewed(held, points), NONE, {})
    spec = figure_spec(output.figures[exits.PATH_FIGURE])
    assert [trace["name"] for trace in spec["data"]] == [
        "95% interval",
        "mean open P&L",
    ]
