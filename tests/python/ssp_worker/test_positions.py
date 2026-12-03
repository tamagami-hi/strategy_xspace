import json
from collections import defaultdict
from dataclasses import replace
from datetime import date
from pathlib import Path

import numpy as np
import pyarrow.parquet as pq
import pytest
from builders import day_row, table_of, trade_row, view_of
from conftest import copy_view

from ssp_worker.analyses import bootstrap, montecarlo, sign_tests, sizing
from ssp_worker.analyses.base import Seeded
from ssp_worker.headline import frame_of, observed
from ssp_worker.inputs import InputRefused, read_view
from ssp_worker.position_inputs import POSITIONS, POSITIONS_FILE, read_positions
from ssp_worker.series import LEGS, POSITIONS as COUNTED, legs_of, trades_of

FIXTURE = Path(__file__).resolve().parents[1] / "fixtures" / "positions"
LEGS_FILE = (
    Path(__file__).resolve().parents[2]
    / "fixtures/examples/positions/run-01a239b9-trades.json"
)
NANO = 10**9


def rust_positions():
    return pq.read_table(FIXTURE / "positions.parquet").to_pylist()


def rust_counted():
    return json.loads((FIXTURE / "counted.json").read_text())


def operator_view(with_positions=True):
    rows = rust_positions()
    nets = defaultdict(int)
    for row in rows:
        nets[row["entry_date"]] += row["net_pnl"] / NANO
    days = [day_row(when, net) for when, net in sorted(nets.items())]
    kept = json.loads(LEGS_FILE.read_text())["trades"]
    legs = [
        trade_row(
            date.fromisoformat(leg["entry_date"]),
            0,
            trade_id=leg["trade_id"],
            leg=leg["leg"],
            entry_ts=leg["entry_ts"],
            exit_ts=leg["exit_ts"],
            net_pnl=int(leg["net_pnl_nano"]),
        )
        for leg in kept
    ]
    view = view_of(days, legs, capital=50_000_000)
    if not with_positions:
        return view
    return replace(view, positions=table_of(rows, POSITIONS))


def seeded():
    return Seeded("20261203", np.random.default_rng(20261203))


def test_the_worker_reads_the_positions_rust_wrote_and_counts_them():
    view = operator_view()
    trades = trades_of(view)
    assert trades.counted == COUNTED
    assert len(trades.net) == 70
    assert len(legs_of(view).net) == 140
    assert int((trades.net > 0).sum()) == 41


@pytest.mark.parametrize(
    "key", ["trades", "win_rate", "avg_win", "avg_loss", "profit_factor"]
)
def test_the_worker_s_trade_figures_agree_with_rust_s_by_position(key):
    found = observed(frame_of(operator_view()))
    expected = rust_counted()[key]["value"]
    assert found[key] == pytest.approx(expected, rel=1e-9)


def test_the_expectancy_per_trade_agrees_with_rust_s_by_position():
    found = observed(frame_of(operator_view()))
    expected = rust_counted()["expectancy_trade"]["value"]
    assert found["expectancy_trade"] == pytest.approx(expected, rel=1e-9)


def test_the_trade_monte_carlo_resamples_70_positions_not_140_legs():
    params = {"reps": 200}
    items = montecarlo.compute(operator_view(), seeded(), params).items
    for key in montecarlo.SPREADS:
        assert items[key]["n"] == 70, key
        assert items[key]["params"]["counted"] == COUNTED, key
    legs = montecarlo.compute(operator_view(False), seeded(), params).items
    assert all(legs[key]["n"] == 140 for key in montecarlo.SPREADS)
    assert all(legs[key]["params"]["counted"] == LEGS for key in montecarlo.SPREADS)


def test_the_binomial_win_rate_test_kelly_and_optimal_f_read_positions():
    view = operator_view()
    win_rate = sign_tests.compute(view, seeded(), {}).items[sign_tests.WIN_RATE]
    assert (win_rate["n"], win_rate["params"]["wins"]) == (70, 41)
    assert win_rate["params"]["counted"] == COUNTED
    sized = sizing.trade_items(view)
    for key in (sizing.DISCRETE, sizing.OPTIMAL_F):
        assert sized[key]["n"] == 70
        assert sized[key]["params"]["counted"] == COUNTED


def test_a_view_written_before_positions_counts_legs_and_says_so():
    view = operator_view(False)
    win_rate = sign_tests.compute(view, seeded(), {}).items[sign_tests.WIN_RATE]
    assert (win_rate["n"], win_rate["params"]["counted"]) == (140, LEGS)
    assert win_rate["params"]["wins"] == 63
    assert trades_of(view).counted == LEGS


def test_a_view_folder_keeps_its_positions_file_beside_its_trades(tmp_path):
    folder = copy_view(tmp_path / "base")
    view = read_positions(folder, read_view(folder))
    assert view.positions.num_rows == view.trades.num_rows
    assert POSITIONS_FILE in view.hashes
    (folder / POSITIONS_FILE).unlink()
    old = read_positions(folder, read_view(folder))
    assert old.positions is None
    assert POSITIONS_FILE not in old.hashes


def test_a_positions_file_with_other_columns_is_refused(tmp_path):
    folder = copy_view(tmp_path / "base")
    fewer = table_of([], POSITIONS[:-1]).replace_schema_metadata({"ssp_schema": "1"})
    pq.write_table(fewer, folder / POSITIONS_FILE)
    with pytest.raises(InputRefused, match="columns"):
        read_positions(folder, read_view(folder))


def test_the_bootstrap_s_trade_items_read_positions_and_say_so():
    items = bootstrap.compute(operator_view(), seeded(), {"reps": 50}).items
    for metric in bootstrap.COUNTED:
        found = items[f"{bootstrap.NAME}.{metric}"]
        assert found["params"]["counted"] == COUNTED, metric
    assert items[f"{bootstrap.NAME}.trades"]["value"] == 70
    assert "counted" not in items[f"{bootstrap.NAME}.net_pnl"]["params"]
