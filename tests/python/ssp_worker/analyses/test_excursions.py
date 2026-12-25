import json
from dataclasses import replace
from pathlib import Path

import numpy as np
import pyarrow.parquet as pq
import pytest
from builders import day_row, session_dates, table_of, trade_row, view_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.charts import compute
from ssp_worker.excursions import NO_CREDIT, NO_PATH, UNMATCHED, credits_of
from ssp_worker.inputs import VIEW_TRADES
from ssp_worker.position_inputs import POSITIONS
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
NANO = 10**9
HOUR = 3_600_000
FIXTURE = Path(__file__).resolve().parents[2] / "fixtures" / "positions"
LEGS_FILE = (
    Path(__file__).resolve().parents[3]
    / "fixtures/examples/positions/run-01a239b9-trades.json"
)


def position_row(number, when, entry_ts, legs=2, net=0, **changed):
    row = {
        "position": number,
        "book": 0,
        "legs": legs,
        "entry_ts": entry_ts,
        "exit_ts": entry_ts + HOUR,
        "entry_date": when,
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
    return row | changed


def straddle_view(positions, legs):
    when = session_dates(3)
    rows = [day_row(day, 0) for day in when]
    view = view_of(rows, legs)
    return replace(view, positions=table_of(positions, POSITIONS))


def two_straddles():
    when = session_dates(2)
    start = [int(day.strftime("%s")) * 1000 for day in when]
    legs = [
        trade_row(
            when[0], 300, trade_id=1, leg=0, entry_ts=start[0], entry_price=10_000
        ),
        trade_row(
            when[0], 100, trade_id=2, leg=1, entry_ts=start[0], entry_price=8_000
        ),
        trade_row(
            when[1], -900, trade_id=3, leg=0, entry_ts=start[1], entry_price=5_000
        ),
        trade_row(
            when[1], 200, trade_id=4, leg=1, entry_ts=start[1], entry_price=5_000
        ),
    ]
    positions = [
        position_row(1, when[0], start[0], net=400, mae=-585_000, mfe=234_000),
        position_row(2, when[1], start[1], net=-700, mae=-650_000, mfe=65_000),
    ]
    return straddle_view(positions, legs)


def test_a_straddle_s_credit_is_the_premium_its_legs_sold():
    found = credits_of(two_straddles())
    assert found.values.tolist() == [18_000 * 65, 10_000 * 65]
    assert found.reasons == (None, None)


def test_one_chart_counts_the_worst_open_losses_above_where_each_trade_went():
    output = compute(two_straddles(), NONE, {})
    spec = figure_spec(output.figures["charts_mae_mfe_credit"])
    counted = spec["data"][2]
    assert counted["type"] == "histogram"
    assert sorted(counted["x"]) == pytest.approx([-100.0, -50.0])
    assert (counted["xaxis"], counted["yaxis"]) == ("x", "y2")
    below, above = spec["layout"]["yaxis"], spec["layout"]["yaxis2"]
    assert below["domain"][1] < above["domain"][0]
    assert above["title"]["text"] == "trades"


def test_mae_and_mfe_are_drawn_once_per_position_as_a_share_of_its_credit():
    output = compute(two_straddles(), NONE, {})
    spec = figure_spec(output.figures["charts_mae_mfe_credit"])
    winners, losers = spec["data"][:2]
    assert winners["x"] == pytest.approx([-50.0])
    assert winners["y"] == pytest.approx([20.0])
    assert losers["x"] == pytest.approx([-100.0])
    assert losers["y"] == pytest.approx([10.0])
    rows = output.tables["charts_mae_mfe"].to_pylist()
    assert [row["mae_pct_of_credit"] for row in rows] == pytest.approx([-50.0, -100.0])
    assert rows[0]["credit"] == 18_000 * 65
    found = output.items["charts.mae_mfe"]
    assert (found["value"], found["n"]) == (2, 2)
    assert found["params"]["counted"] == "positions"
    assert "charts_mae_mfe" not in output.figures


def test_a_position_that_paid_a_net_debit_has_no_share_of_credit_and_says_why():
    view = two_straddles()
    legs = view.trades.to_pylist()
    legs[2]["side"], legs[3]["side"] = 1, 1
    view = replace(view, trades=table_of(legs, VIEW_TRADES))
    found = credits_of(view)
    assert np.isnan(found.values[1])
    assert found.reasons[1] == NO_CREDIT
    output = compute(view, NONE, {})
    rows = output.tables["charts_mae_mfe"].to_pylist()
    assert rows[1]["mae_pct_of_credit"] is None and rows[1]["unknown"] == NO_CREDIT
    assert output.items["charts.mae_mfe"]["value"] == 1
    assert output.items["charts.mae_mfe"]["params"]["unknown"] == {NO_CREDIT: 1}


def test_a_position_whose_path_gave_no_mae_says_so():
    view = two_straddles()
    positions = view.positions.to_pylist()
    positions[0] |= {"mae": None, "mfe": None}
    view = replace(view, positions=table_of(positions, POSITIONS))
    rows = compute(view, NONE, {}).tables["charts_mae_mfe"].to_pylist()
    assert rows[0]["unknown"] == NO_PATH
    assert rows[0]["mae_pct_of_credit"] is None


def test_a_position_whose_legs_do_not_add_up_is_unknown_never_guessed():
    view = two_straddles()
    positions = view.positions.to_pylist()
    positions[1]["legs"] = 3
    view = replace(view, positions=table_of(positions, POSITIONS))
    found = credits_of(view)
    assert found.reasons == (None, UNMATCHED)


def test_with_nothing_known_no_figure_is_drawn_and_the_item_says_why():
    view = two_straddles()
    positions = [row | {"mae": None} for row in view.positions.to_pylist()]
    view = replace(view, positions=table_of(positions, POSITIONS))
    output = compute(view, NONE, {})
    assert "charts_mae_mfe_credit" not in output.figures
    found = output.items["charts.mae_mfe"]
    assert found["value"] is None
    assert found["params"]["reason"] == f"{NO_PATH}: 2 of 2 positions"


def test_a_view_from_before_positions_counts_each_leg_by_itself():
    view = replace(two_straddles(), positions=None)
    found = credits_of(view)
    assert found.values.tolist() == [650_000, 520_000, 325_000, 325_000]
    output = compute(view, NONE, {})
    assert output.items["charts.mae_mfe"]["params"]["counted"] == "legs"


def test_every_leg_of_the_operator_s_two_book_run_finds_its_one_position():
    positions = pq.read_table(FIXTURE / "positions.parquet").to_pylist()
    kept = json.loads(LEGS_FILE.read_text())["trades"]
    legs = [
        trade_row(
            session_dates(1)[0],
            0,
            trade_id=leg["trade_id"],
            leg=leg["leg"],
            entry_ts=leg["entry_ts"],
            exit_ts=leg["exit_ts"],
            gross_pnl=leg["gross_pnl"],
        )
        for leg in kept
    ]
    view = replace(view_of([], legs), positions=table_of(positions, POSITIONS))
    found = credits_of(view)
    assert found.reasons == (None,) * 70
    assert found.values.sum() == 140 * 10_000 * 65


def test_two_side_books_held_at_once_each_find_their_own_leg():
    when = session_dates(1)[0]
    start = int(when.strftime("%s")) * 1000
    call = trade_row(when, 300, trade_id=1, entry_ts=start, exit_ts=start + 6 * HOUR)
    put = trade_row(
        when,
        -200,
        trade_id=2,
        leg=0,
        option_type="PE",
        entry_ts=start + HOUR,
        exit_ts=start + 2 * HOUR,
        entry_price=8_000,
    )
    positions = [
        position_row(1, when, start, legs=1, net=300, exit_ts=start + 6 * HOUR),
        position_row(2, when, start + HOUR, legs=1, net=-200, book=1),
    ]
    view = view_of([day_row(when, 100)], [call, put])
    found = credits_of(replace(view, positions=table_of(positions, POSITIONS)))
    assert found.reasons == (None, None)
    assert found.values.tolist() == [10_000 * 65, 8_000 * 65]
