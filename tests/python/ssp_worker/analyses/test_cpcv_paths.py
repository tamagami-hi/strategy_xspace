import json
import shutil

import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from builders import (
    known_paths,
    known_pbo,
    typed_values,
    unknown_figure,
    write_cscv,
    write_paths,
    write_validation,
)
from conftest import RESULTS
from test_pbo import ROWS, analysed, folder_of, job_in, rewritten

from ssp_worker.analyses import SWEEP_FULL, WALK_FORWARD_FULL
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.cpcv_paths import MEDIAN, compute
from ssp_worker.child import run
from ssp_worker.inputs import InputRefused
from ssp_worker.sweep_inputs import read_sweep
from ssp_worker.report import checked, figure_spec

HISTOGRAM = "cpcv_paths_histogram"
SHARPES = [-0.2, -0.1, -0.1, 0.0, 0.05, 0.1, 0.1, 0.2, 0.3, 0.6]
PATHS = known_paths(0.075, 6, 10)
PBO = known_pbo(0.5, 4, 6)
RUST_VIEW = "sweep/analysis/base/view"


def one_scope(tmp_path, paths=PATHS, sharpes=SHARPES):
    folder, listed = folder_of(tmp_path)
    write_validation(folder, [(None, PBO)], {None: paths})
    write_cscv(folder, ROWS)
    if sharpes is not None:
        write_paths(folder, sharpes)
    return folder, listed


def data_of(output, name=HISTOGRAM):
    assert name in output.figures, sorted(output.figures)
    return figure_spec(output.figures[name])


def item_of(output, name=MEDIAN):
    assert name in output.items, sorted(output.items)
    return output.items[name]


def paths_of(folder, listed):
    return compute(read_sweep(folder, listed), Seeded("1", None), {})


def test_the_histogram_counts_the_paths_in_numpy_s_auto_bins(tmp_path):
    spec = data_of(paths_of(*one_scope(tmp_path)))
    assert len(spec["data"]) == 1
    bars = spec["data"][0]
    assert bars["y"] == [3, 4, 1, 1, 1]
    assert bars["x"] == pytest.approx([-0.12, 0.04, 0.2, 0.36, 0.52])
    assert bars["width"] == pytest.approx(0.16)


def test_the_histogram_marks_zero_and_calls_the_sharpes_daily(tmp_path):
    layout = data_of(paths_of(*one_scope(tmp_path)))["layout"]
    assert [(shape["x0"], shape["x1"]) for shape in layout["shapes"]] == [(0.0, 0.0)]
    assert "below zero" in layout["annotations"][0]["text"]
    assert "daily" in layout["xaxis"]["title"]["text"]
    assert layout["yaxis"]["title"]["text"] == "paths"


def test_the_item_quotes_rust_s_figure_and_how_it_was_drawn(tmp_path):
    found = item_of(paths_of(*one_scope(tmp_path)))
    assert (found["value"], found["n"]) == (0.075, 10)
    assert found["unit"] == "daily Sharpe ratio"
    assert found["params"] == {
        "window": None,
        "groups": 6,
        "spread": 0.25,
        "below_zero": 0.3,
        "trials": 5,
        "left_out": 0,
        "sharpe_basis": "pnl_no_risk_free_deduction",
        "bins": "numpy's auto rule",
        "figures": [HISTOGRAM],
    }


def test_a_single_path_has_no_spread_and_still_draws_its_one_value(tmp_path):
    figure = known_paths(0.4, 2, 1, spread=None, below_zero=0.0)
    output = paths_of(*one_scope(tmp_path, figure, [0.4]))
    assert item_of(output)["params"]["spread"] is None
    bars = data_of(output)["data"][0]
    assert bars["y"] == [1]
    assert bars["x"] == pytest.approx([0.4])


@pytest.mark.parametrize(
    "sharpes", [[], SHARPES, None], ids=["empty", "stale", "absent"]
)
def test_an_unknown_figure_draws_nothing_whatever_the_file_holds(tmp_path, sharpes):
    figure = unknown_figure("too_few_sessions", trials=4, left_out=1)
    output = paths_of(*one_scope(tmp_path, figure, sharpes))
    assert output.figures == {}
    found = item_of(output)
    assert (found["value"], found["n"]) == (None, 0)
    assert found["params"] == {
        "window": None,
        "reason": "The CPCV paths are unknown (too_few_sessions), so nothing is drawn",
        "trials": 4,
        "left_out": 1,
    }


def test_a_sweep_with_no_validation_json_says_so_and_is_not_refused(tmp_path):
    output = paths_of(*folder_of(tmp_path))
    assert output.figures == {}
    found = item_of(output)
    assert (found["value"], found["n"]) == (None, 0)
    assert found["needs"] == "validation.json"
    assert "ended before" in found["params"]["reason"]


def test_a_validation_json_from_before_the_paths_says_so_and_keeps_pbo(tmp_path):
    folder, listed = folder_of(tmp_path)
    write_validation(folder, [(None, PBO)])
    write_cscv(folder, ROWS)
    output = paths_of(folder, listed)
    assert output.figures == {}
    found = item_of(output)
    assert found["value"] is None
    assert found["needs"] == "cpcv_paths"
    assert "ended before" in found["params"]["reason"]
    assert sorted(analysed(folder, listed).figures) == [
        "pbo_logit_histogram",
        "pbo_scatter",
    ]


def test_the_paths_draw_while_pbo_is_unknown(tmp_path):
    folder, listed = folder_of(tmp_path)
    write_validation(folder, [(None, unknown_figure("too_few_trials"))], {None: PATHS})
    write_paths(folder, SHARPES)
    assert sorted(paths_of(folder, listed).figures) == [HISTOGRAM]
    assert analysed(folder, listed).figures == {}


def test_a_sweep_with_no_scope_says_so(tmp_path):
    folder, listed = folder_of(tmp_path)
    write_validation(folder, [])
    output = paths_of(folder, listed)
    assert output.figures == {}
    assert item_of(output)["params"] == {"reason": "validation.json holds no scope"}


def walked(tmp_path):
    folder, listed = folder_of(tmp_path, "walk_forward")
    unknown = unknown_figure("too_few_trials")
    write_validation(
        folder,
        [(0, unknown), (1, unknown), (2, unknown)],
        {
            0: PATHS,
            1: unknown_figure("constant_series"),
            2: known_paths(-0.5, 4, 3),
        },
    )
    write_paths(folder, SHARPES, 0)
    write_paths(folder, [], 1)
    write_paths(folder, [-1.0, -0.5, 0.0], 2)
    return folder, listed


def test_a_walk_forward_draws_each_window_from_its_own_table(tmp_path):
    output = paths_of(*walked(tmp_path))
    assert sorted(output.figures) == [f"{HISTOGRAM}_0", f"{HISTOGRAM}_2"]
    first = data_of(output, f"{HISTOGRAM}_0")
    assert sum(first["data"][0]["y"]) == 10
    third = data_of(output, f"{HISTOGRAM}_2")
    assert sum(third["data"][0]["y"]) == 3
    assert "window 2" in third["layout"]["title"]["text"]


def test_a_walk_forward_gives_each_window_its_own_item(tmp_path):
    output = paths_of(*walked(tmp_path))
    assert sorted(output.items) == [f"{MEDIAN}.{window}" for window in (0, 1, 2)]
    assert item_of(output, f"{MEDIAN}.0")["params"]["figures"] == [f"{HISTOGRAM}_0"]
    assert item_of(output, f"{MEDIAN}.2")["value"] == -0.5
    empty = item_of(output, f"{MEDIAN}.1")
    assert (empty["value"], empty["params"]["window"]) == (None, 1)
    assert "constant_series" in empty["params"]["reason"]


def test_both_suites_run_it():
    assert "cpcv_paths" in SWEEP_FULL
    assert "cpcv_paths" in WALK_FORWARD_FULL


def test_a_known_figure_whose_table_is_gone_is_refused_naming_it(tmp_path):
    folder, listed = one_scope(tmp_path, sharpes=None)
    with pytest.raises(InputRefused, match="cpcv.parquet is missing"):
        paths_of(folder, listed)


def test_a_table_short_of_the_paths_is_refused(tmp_path):
    folder, listed = one_scope(tmp_path, sharpes=SHARPES[:9])
    with pytest.raises(InputRefused, match="holds 9 paths, not 10"):
        paths_of(folder, listed)


@pytest.mark.parametrize(
    ("metadata", "said"),
    [({"ssp_schema": "2"}, "ssp_schema 2"), (None, "carries no ssp_schema")],
)
def test_a_table_of_another_schema_is_refused(tmp_path, metadata, said):
    folder, listed = one_scope(tmp_path)
    rewritten(folder / "view" / "cpcv.parquet", metadata)
    with pytest.raises(InputRefused, match=said):
        paths_of(folder, listed)


def test_a_table_with_other_columns_is_refused_naming_them(tmp_path):
    folder, listed = one_scope(tmp_path)
    path = folder / "view" / "cpcv.parquet"
    table = pq.read_table(path).rename_columns(["route", "sharpe"])
    pq.write_table(table.replace_schema_metadata({"ssp_schema": "1"}), path)
    with pytest.raises(InputRefused, match="columns are not ssp_schema 1's: route"):
        paths_of(folder, listed)


def test_a_table_of_another_type_is_refused(tmp_path):
    folder, listed = one_scope(tmp_path)
    path = folder / "view" / "cpcv.parquet"
    wide = pq.read_table(path).cast(
        pa.schema([("path", pa.int64()), ("sharpe", pa.float64())])
    )
    pq.write_table(wide.replace_schema_metadata({"ssp_schema": "1"}), path)
    with pytest.raises(InputRefused, match="columns are not ssp_schema 1's"):
        paths_of(folder, listed)


@pytest.mark.parametrize(
    "figure",
    [
        None,
        "none",
        {"value": None, "unknown": None},
        unknown_figure("x") | {"unknown": None},
        PATHS | {"value": {"paths": 10}},
    ],
    ids=["null", "text", "no counts", "no reason", "short value"],
)
def test_a_figure_of_another_shape_is_refused(tmp_path, figure):
    folder, listed = one_scope(tmp_path)
    path = folder / "view" / "validation.json"
    record = json.loads(path.read_text())
    record["scopes"][0]["cpcv_paths"] = figure
    path.write_text(json.dumps(record))
    with pytest.raises(InputRefused, match="validation.json"):
        paths_of(folder, listed)


def test_a_later_release_s_added_keys_are_read(tmp_path):
    folder, listed = one_scope(tmp_path)
    path = folder / "view" / "validation.json"
    record = json.loads(path.read_text())
    record["scopes"][0]["cpcv_paths"]["added"] = 1
    record["scopes"][0]["cpcv_paths"]["value"]["added"] = 1
    path.write_text(json.dumps(record))
    assert item_of(paths_of(folder, listed))["value"] == 0.075


def test_only_the_files_drawn_from_are_hashed_for_the_manifest(tmp_path):
    folder, listed = walked(tmp_path)
    hashes = read_sweep(folder, listed).hashes
    assert {name for name in hashes if name.startswith("view/")} == {
        "view/summary.parquet",
        "view/validation.json",
        "view/cpcv.0.parquet",
        "view/cpcv.2.parquet",
    }


def paths_job(folder, listed):
    return job_in(folder, listed) | {"analyses": ["cpcv_paths"]}


def test_the_child_writes_a_figure_that_passes_the_supervisor_s_check(tmp_path):
    folder, listed = one_scope(tmp_path)
    run(folder, paths_job(folder, listed))
    found = checked(folder)
    assert (found["status"], found["figures"]) == ("complete", [HISTOGRAM])
    written = json.loads((folder / "figures" / f"{HISTOGRAM}.json").read_text())
    assert written["data"][0]["y"] == [3, 4, 1, 1, 1]
    inputs = json.loads((folder / "manifest.json").read_text())["inputs"]
    assert {"view/validation.json", "view/cpcv.parquet"} <= set(inputs)


def test_the_tables_rust_wrote_are_drawn_value_for_value(tmp_path, written):
    folder, listed = folder_of(tmp_path)
    for name in ("cscv.parquet", "cpcv.parquet"):
        shutil.copy(RESULTS / RUST_VIEW / name, folder / "view")
    write_validation(folder, [(None, PBO)], {None: known_paths(0.14, 4, 3)})
    bars = data_of(paths_of(folder, listed))["data"][0]
    assert bars["y"] == [1, 1, 1]
    sharpes = [row["sharpe"] for row in written[f"{RUST_VIEW}/cpcv.parquet"]]
    assert (min(bars["x"]) - bars["width"] / 2) == pytest.approx(min(sharpes))
    assert (max(bars["x"]) + bars["width"] / 2) == pytest.approx(max(sharpes))
    points = data_of(analysed(folder, listed), "pbo_scatter")["data"][0]
    rows = written[f"{RUST_VIEW}/cscv.parquet"]
    assert typed_values(points["x"]) == [row["in_sample"] for row in rows]
    assert typed_values(points["y"]) == [row["out_of_sample"] for row in rows]


def test_the_same_table_gives_the_same_bytes(tmp_path):
    folder, listed = one_scope(tmp_path)
    job = paths_job(folder, listed)
    names = ["report.json", f"figures/{HISTOGRAM}.json"]
    run(folder, job)
    assert checked(folder)["figures"] == [HISTOGRAM]
    first = [(folder / name).read_bytes() for name in names]
    run(folder, job)
    assert [(folder / name).read_bytes() for name in names] == first
