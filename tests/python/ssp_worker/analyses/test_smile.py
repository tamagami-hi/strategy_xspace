import json
import shutil
from dataclasses import replace
from datetime import date
from pathlib import Path

import numpy as np
import plotly.graph_objects as go
import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from builders import daily_view
from conftest import copy_view, run_child, write_job

from ssp_worker.analyses import ANALYSES, FULL
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.smile import (
    FIGURES,
    ITEMS,
    NAME,
    NEEDS_CHAIN,
    NO_KNOWN,
    compute,
    key,
)
from ssp_worker.inputs import InputRefused, Smile
from ssp_worker.job_record import analyses_of
from ssp_worker.smile_inputs import RECORD_FILE, ROWS_FILE, SMILE_ROWS, read_smile

COMMITTED = Path(__file__).parents[2] / "fixtures" / "smile" / "smile.parquet"
RATE = {"id": 7, "effective_from": "2026-01-01", "rate_ppb": 55_000_000}
RECORD = {
    "view": "base",
    "has_chain": True,
    "days_kept": 3,
    "risk_free_rates": [RATE],
    "ssp_core_version": "0.1.0",
}
NONE = Seeded("1", np.random.default_rng(1))
FIRST = date(2026, 10, 26)
SECOND = date(2026, 10, 27)
THIRD = date(2026, 10, 28)


def row(when, moment, reversal=None, butterfly=None, slope=None, unknown=None):
    return {
        "date": when,
        "moment": moment,
        "ts": 1_793_000_000_000,
        "forward_paise": 2_456_706.5,
        "years": 0.0171,
        "iv_atm": 0.13,
        "iv_call_25": 0.1239,
        "iv_put_25": 0.1407,
        "risk_reversal": reversal,
        "butterfly": butterfly,
        "slope": slope,
        "slope_strikes": None if slope is None else 14,
        "risk_free_rate_id": 7,
        "unknown": unknown,
    }


def table_of(rows):
    arrays = {
        name: pa.array([found[name] for found in rows], kind)
        for name, kind in SMILE_ROWS
    }
    return pa.table(arrays)


def view_of(rows, record=RECORD):
    return replace(daily_view([100]), smile=Smile(table_of(rows), record))


ROWS = [
    row(FIRST, "open", -0.02, 0.001, -0.01),
    row(FIRST, "close", -0.01, 0.003, -0.03),
    row(SECOND, "open", -0.04, unknown="no_atm"),
    row(SECOND, "entry", -0.03, 0.002, -0.02),
    row(SECOND, "close", unknown="call_gap"),
    row(THIRD, "open", -0.03, 0.005, -0.04),
    row(THIRD, "close", unknown="no_atm"),
]


def test_each_item_is_the_median_of_its_moment_s_known_rows_worked_by_hand():
    items = compute(view_of(ROWS), NONE, {}).items
    assert set(items) == set(ITEMS) and len(items) == 9
    reversal = items[key("risk_reversal", "open")]
    assert reversal["value"] == pytest.approx(-0.03)
    assert reversal["n"] == 3
    butterfly = items[key("butterfly", "open")]
    assert butterfly["value"] == pytest.approx(0.003)
    assert butterfly["n"] == 2
    assert items[key("slope", "close")]["value"] == pytest.approx(-0.03)
    assert items[key("slope", "close")]["n"] == 1


def test_an_item_names_its_moment_days_reasons_and_the_rate_row_used():
    params = compute(view_of(ROWS), NONE, {}).items[key("butterfly", "open")]["params"]
    assert params == {
        "moment": "open",
        "days": 3,
        "unknown": {"no_atm": 1},
        "risk_free_rates": [RATE],
        "reading": "2 of the view's 3 kept days read: 1 with no IV at the forward",
    }
    close = compute(view_of(ROWS), NONE, {}).items[key("butterfly", "close")]["params"]
    assert close["unknown"] == {"call_gap": 1, "no_atm": 1}


def test_the_basis_says_plainly_which_kept_days_it_left_out():
    rows = [
        row(FIRST, "entry", -0.02, 0.01, 0.1),
        row(SECOND, "entry", unknown="call_unreached"),
    ]
    items = compute(view_of(rows), NONE, {}).items
    found = items[key("risk_reversal", "entry")]
    assert found["n"] == 1
    assert found["params"].get("reading") == (
        "1 of the view's 3 kept days read: 1 had no entry, "
        "1 where the 25-delta call lies beyond the strikes captured"
    )


def test_a_row_that_knows_the_measure_is_not_counted_against_it():
    rows = [
        row(FIRST, "open", -0.02, 0.01, 0.1),
        row(SECOND, "open", -0.04, unknown="no_atm"),
        row(THIRD, "open", -0.03, 0.02, 0.2),
    ]
    items = compute(view_of(rows), NONE, {}).items
    assert "reading" not in items[key("risk_reversal", "open")]["params"]
    assert items[key("butterfly", "open")]["params"].get("reading") == (
        "2 of the view's 3 kept days read: 1 with no IV at the forward"
    )


def test_a_measure_no_row_knows_is_null_and_says_why():
    rows = [row(FIRST, "open", unknown="no_rate")]
    found = compute(view_of(rows), NONE, {}).items[key("slope", "open")]
    assert (found["value"], found["n"]) == (None, 0)
    assert found["params"]["reason"] == NO_KNOWN
    entry = compute(view_of(rows), NONE, {}).items[key("slope", "entry")]
    assert entry["value"] is None
    assert entry["params"]["days"] == 0


def test_a_stock_reads_needs_and_draws_nothing():
    rows = table_of([])
    view = replace(daily_view([100]), smile=Smile(rows, RECORD | {"has_chain": False}))
    output = compute(view, NONE, {})
    assert {found["needs"] for found in output.items.values()} == {NEEDS_CHAIN}
    assert all(found["value"] is None for found in output.items.values())
    assert output.tables == {} and output.figures == {}


def test_a_view_with_no_rows_is_refused_for_it_cannot_be_a_smile():
    with pytest.raises(InputRefused, match="smile.parquet"):
        compute(daily_view([100]), NONE, {})


def test_the_table_is_the_rows_and_each_figure_leaves_an_unknown_as_a_gap():
    output = compute(view_of(ROWS), NONE, {})
    assert output.tables[NAME].num_rows == len(ROWS)
    assert set(output.figures) == set(FIGURES)
    figure = output.figures["smile_close"]
    assert isinstance(figure, go.Figure)
    traces = {trace.name: trace for trace in figure.data}
    assert set(traces) == {"25-delta risk reversal", "25-delta butterfly", "Slope"}
    butterfly = traces["25-delta butterfly"]
    assert list(butterfly.x) == [str(FIRST), str(SECOND), str(THIRD)]
    assert list(butterfly.y) == [0.003, None, None]


def test_a_measure_no_row_knows_has_no_line_and_a_moment_with_none_no_figure():
    rows = [row(FIRST, "open", -0.02), row(FIRST, "close", unknown="no_atm")]
    figures = compute(view_of(rows), NONE, {}).figures
    assert set(figures) == {"smile_open"}
    names = [trace.name for trace in figures["smile_open"].data]
    assert names == ["25-delta risk reversal"]


def test_a_stock_s_items_keep_the_method_and_unit_they_have_when_known():
    known = compute(view_of(ROWS), NONE, {}).items
    record = RECORD | {"has_chain": False}
    view = replace(daily_view([100]), smile=Smile(table_of([]), record))
    stock = compute(view, NONE, {}).items
    for name in ITEMS:
        assert stock[name]["method"] == known[name]["method"]
        assert stock[name]["unit"] == known[name]["unit"]


def test_it_is_asked_for_and_no_part_of_full():
    assert NAME not in FULL
    assert NAME in ANALYSES
    assert analyses_of({"kind": "smile"}, None) == [NAME]


def marked(table):
    return table.replace_schema_metadata({"ssp_schema": "1"})


def smile_folder(tmp_path, rows=ROWS, record=RECORD):
    folder = tmp_path / "base-smile"
    copy_view(folder)
    pq.write_table(marked(table_of(rows)), folder / ROWS_FILE)
    (folder / RECORD_FILE).write_text(json.dumps(record | {"ssp_schema": 1}))
    return folder


def test_rows_rust_wrote_read_with_their_values_and_every_reason(tmp_path):
    folder = smile_folder(tmp_path)
    shutil.copy(COMMITTED, folder / ROWS_FILE)
    view = read_smile(folder, daily_view([100]))
    rows = view.smile.rows.to_pylist()
    assert rows[0]["moment"] == "entry"
    assert rows[0]["slope_strikes"] == 14
    assert rows[0]["butterfly"] == 0.0023
    assert rows[0]["unknown"] is None
    assert rows[1]["unknown"] == "no_frame"
    assert rows[-1]["unknown"] == "no_market_data"


def test_reading_adds_both_files_to_the_inputs_hashed(tmp_path):
    folder = smile_folder(tmp_path)
    view = read_smile(folder, daily_view([100]))
    assert {ROWS_FILE, RECORD_FILE} <= set(view.hashes)
    assert view.smile.record == RECORD


def test_a_folder_with_no_rows_leaves_the_view_as_it_is(tmp_path):
    view = daily_view([100])
    assert read_smile(tmp_path, view) is view


def test_a_table_of_other_columns_is_refused(tmp_path):
    folder = smile_folder(tmp_path)
    other = marked(table_of(ROWS).drop_columns(["slope_strikes"]))
    pq.write_table(other, folder / ROWS_FILE)
    with pytest.raises(InputRefused, match="columns"):
        read_smile(folder, daily_view([100]))


def test_a_record_of_other_keys_is_refused(tmp_path):
    folder = smile_folder(tmp_path, record=RECORD | {"extra": 1})
    with pytest.raises(InputRefused, match="extra"):
        read_smile(folder, daily_view([100]))


def test_the_same_rows_analysed_twice_give_a_byte_identical_report(tmp_path):
    reports = []
    for name in ("first", "second"):
        folder = smile_folder(tmp_path / name)
        write_job(folder, analyses=[NAME], kind=NAME)
        assert run_child(folder).returncode == 0
        reports.append((folder / "report.json").read_bytes())
    assert reports[0] == reports[1]
    written = json.loads(reports[0])
    assert written["status"] == "complete"
    assert written["figures"] == sorted(FIGURES)
    assert written["tables"] == [NAME]
