import json

import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from builders import (
    known_pbo,
    trial_of,
    typed_values,
    unknown_figure,
    write_cscv,
    write_sweep,
    write_validation,
)

from ssp_worker.analyses import SWEEP_FULL, WALK_FORWARD_FULL
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.pbo import PROBABILITY, compute
from ssp_worker.child import run
from ssp_worker.inputs import InputRefused
from ssp_worker.sweep_inputs import read_sweep
from ssp_worker.report import checked, figure_spec

HISTOGRAM = "pbo_logit_histogram"
SCATTER = "pbo_scatter"
ROWS = [
    (0.9, -0.4, -1.0),
    (0.8, -0.1, -0.5),
    (0.7, 0.0, 0.0),
    (0.6, 0.1, 0.5),
    (0.4, 0.3, 1.0),
    (0.2, 0.6, 2.0),
]
PBO = known_pbo(0.5, 4, 6)
OTHER_ROWS = [(1.5, -0.5, -2.0), (1.25, 0.25, 0.75)]
OTHER_PBO = known_pbo(0.5, 2, 2)


def folder_of(tmp_path, kind="grid"):
    folder = tmp_path / "base"
    trials = [trial_of(0, [1, 2]), trial_of(1, [3, 4])]
    return folder, write_sweep(folder, trials, tmp_path / "runs", kind)


def analysed(folder, listed):
    return compute(read_sweep(folder, listed), Seeded("1", None), {})


def one_scope(tmp_path, pbo=PBO, rows=ROWS):
    folder, listed = folder_of(tmp_path)
    write_validation(folder, [(None, pbo)])
    if rows is not None:
        write_cscv(folder, rows)
    return folder, listed


def data_of(output, name):
    assert name in output.figures, sorted(output.figures)
    return figure_spec(output.figures[name])


def item_of(output, name=PROBABILITY):
    assert name in output.items, sorted(output.items)
    return output.items[name]


def test_the_histogram_counts_the_table_s_logits_in_numpy_s_auto_bins(tmp_path):
    spec = data_of(analysed(*one_scope(tmp_path)), HISTOGRAM)
    assert len(spec["data"]) == 1
    bars = spec["data"][0]
    assert bars["y"] == [2, 1, 2, 1]
    assert bars["x"] == pytest.approx([-0.625, 0.125, 0.875, 1.625])
    assert bars["width"] == pytest.approx(0.75)


def test_the_histogram_marks_zero_where_a_combination_counts_as_overfit(tmp_path):
    layout = data_of(analysed(*one_scope(tmp_path)), HISTOGRAM)["layout"]
    assert [(shape["x0"], shape["x1"]) for shape in layout["shapes"]] == [(0.0, 0.0)]
    assert "at or below zero" in layout["annotations"][0]["text"]


def test_the_scatter_draws_every_combination_s_two_sharpe_ratios(tmp_path):
    spec = data_of(analysed(*one_scope(tmp_path)), SCATTER)
    assert len(spec["data"]) == 1
    points = spec["data"][0]
    assert typed_values(points["x"]) == [row[0] for row in ROWS]
    assert typed_values(points["y"]) == [row[1] for row in ROWS]
    assert points["mode"] == "markers"


def test_the_item_quotes_rust_s_figure_and_how_the_figures_were_drawn(tmp_path):
    found = item_of(analysed(*one_scope(tmp_path)))
    assert (found["value"], found["n"], found["unit"]) == (0.5, 6, "probability")
    assert found["params"] == {
        "window": None,
        "threshold": 0.05,
        "groups": 4,
        "trials": 5,
        "left_out": 0,
        "sharpe_basis": "pnl_no_risk_free_deduction",
        "bins": "numpy's auto rule",
        "figures": [HISTOGRAM, SCATTER],
    }


@pytest.mark.parametrize("rows", [[], ROWS, None], ids=["empty", "stale", "absent"])
def test_an_unknown_figure_draws_nothing_whatever_the_file_holds(tmp_path, rows):
    pbo = unknown_figure("too_few_trials", trials=1)
    output = analysed(*one_scope(tmp_path, pbo, rows))
    assert output.figures == {}
    found = item_of(output)
    assert (found["value"], found["n"]) == (None, 0)
    assert found["params"] == {
        "window": None,
        "reason": "PBO is unknown (too_few_trials), so nothing is drawn",
        "trials": 1,
        "left_out": 0,
    }


def test_an_older_sweep_with_neither_file_says_so_and_is_not_refused(tmp_path):
    output = analysed(*folder_of(tmp_path))
    assert output.figures == {}
    found = item_of(output)
    assert (found["value"], found["n"]) == (None, 0)
    assert found["needs"] == "validation.json"
    assert "ended before" in found["params"]["reason"]


def test_a_sweep_with_no_scope_says_so(tmp_path):
    folder, listed = folder_of(tmp_path)
    write_validation(folder, [])
    output = analysed(folder, listed)
    assert output.figures == {}
    found = item_of(output)
    assert found["value"] is None
    assert found["params"] == {"reason": "validation.json holds no scope"}


def walked(tmp_path):
    folder, listed = folder_of(tmp_path, "walk_forward")
    write_validation(
        folder,
        [(0, PBO), (1, unknown_figure("constant_series")), (2, OTHER_PBO)],
    )
    write_cscv(folder, ROWS, 0)
    write_cscv(folder, [], 1)
    write_cscv(folder, OTHER_ROWS, 2)
    return folder, listed


def test_a_walk_forward_draws_each_window_from_its_own_table(tmp_path):
    output = analysed(*walked(tmp_path))
    assert sorted(output.figures) == [
        f"{HISTOGRAM}_0",
        f"{HISTOGRAM}_2",
        f"{SCATTER}_0",
        f"{SCATTER}_2",
    ]
    second = data_of(output, f"{SCATTER}_2")
    assert typed_values(second["data"][0]["x"]) == [1.5, 1.25]
    assert typed_values(second["data"][0]["y"]) == [-0.5, 0.25]
    assert "window 2" in second["layout"]["title"]["text"]
    first = data_of(output, f"{SCATTER}_0")["data"][0]
    assert typed_values(first["x"]) == [row[0] for row in ROWS]


def test_a_walk_forward_gives_each_window_its_own_item(tmp_path):
    items = analysed(*walked(tmp_path)).items
    assert sorted(items) == [f"{PROBABILITY}.{window}" for window in (0, 1, 2)]
    assert items[f"{PROBABILITY}.0"]["params"]["figures"] == [
        f"{HISTOGRAM}_0",
        f"{SCATTER}_0",
    ]
    empty = items[f"{PROBABILITY}.1"]
    assert (empty["value"], empty["params"]["window"]) == (None, 1)
    assert "constant_series" in empty["params"]["reason"]


def test_both_suites_run_it():
    assert "pbo" in SWEEP_FULL
    assert "pbo" in WALK_FORWARD_FULL


def test_a_known_pbo_whose_table_is_gone_is_refused_naming_it(tmp_path):
    folder, listed = one_scope(tmp_path, rows=None)
    with pytest.raises(InputRefused, match="cscv.parquet is missing"):
        analysed(folder, listed)


def test_a_table_short_of_the_combinations_is_refused(tmp_path):
    folder, listed = one_scope(tmp_path, rows=ROWS[:5])
    with pytest.raises(InputRefused, match="holds 5 combinations, not 6"):
        analysed(folder, listed)


def rewritten(path, metadata):
    table = pq.read_table(path)
    pq.write_table(table.replace_schema_metadata(metadata), path)


@pytest.mark.parametrize(
    ("metadata", "said"),
    [({"ssp_schema": "1"}, "ssp_schema 1"), (None, "carries no ssp_schema")],
)
def test_a_table_of_another_schema_is_refused(tmp_path, metadata, said):
    folder, listed = one_scope(tmp_path)
    rewritten(folder / "view" / "cscv.parquet", metadata)
    with pytest.raises(InputRefused, match=said):
        analysed(folder, listed)


def test_a_table_with_other_columns_is_refused_naming_them(tmp_path):
    folder, listed = one_scope(tmp_path)
    path = folder / "view" / "cscv.parquet"
    table = pq.read_table(path).rename_columns(["inside", "outside", "logit"])
    pq.write_table(table.replace_schema_metadata({"ssp_schema": "2"}), path)
    with pytest.raises(InputRefused, match="columns are not ssp_schema 2's: inside"):
        analysed(folder, listed)


def test_a_table_of_another_type_is_refused(tmp_path):
    folder, listed = one_scope(tmp_path)
    path = folder / "view" / "cscv.parquet"
    table = pq.read_table(path)
    narrow = table.cast(
        pa.schema([(name, pa.float32()) for name in table.column_names])
    )
    pq.write_table(narrow.replace_schema_metadata({"ssp_schema": "2"}), path)
    with pytest.raises(InputRefused, match="columns are not ssp_schema 2's"):
        analysed(folder, listed)


def test_validation_json_of_another_schema_is_refused(tmp_path):
    folder, listed = one_scope(tmp_path)
    path = folder / "view" / "validation.json"
    path.write_text(json.dumps(json.loads(path.read_text()) | {"ssp_schema": 1}))
    with pytest.raises(InputRefused, match="ssp_schema 1"):
        analysed(folder, listed)


@pytest.mark.parametrize(
    "scopes",
    [
        "none",
        ["none"],
        [{"window": None}],
        [{"window": None, "pbo": {"value": None, "unknown": None}}],
        [{"window": "../x", "pbo": unknown_figure("too_few_trials")}],
        [{"window": None, "pbo": PBO | {"value": {"pbo": 0.5}}}],
    ],
    ids=["no list", "no scope", "no pbo", "no reason", "bad window", "short value"],
)
def test_validation_json_of_another_shape_is_refused(tmp_path, scopes):
    folder, listed = one_scope(tmp_path)
    path = folder / "view" / "validation.json"
    path.write_text(json.dumps(json.loads(path.read_text()) | {"scopes": scopes}))
    with pytest.raises(InputRefused, match="validation.json"):
        analysed(folder, listed)


def test_a_later_release_s_added_keys_are_read(tmp_path):
    folder, listed = one_scope(tmp_path)
    path = folder / "view" / "validation.json"
    record = json.loads(path.read_text())
    record["added"] = 1
    record["scopes"][0]["added"] = 1
    record["scopes"][0]["pbo"]["added"] = 1
    record["scopes"][0]["pbo"]["value"]["added"] = 1
    path.write_text(json.dumps(record))
    assert item_of(analysed(folder, listed))["value"] == 0.5


def test_only_the_files_drawn_from_are_hashed_for_the_manifest(tmp_path):
    folder, listed = walked(tmp_path)
    hashes = read_sweep(folder, listed).hashes
    assert {name for name in hashes if name.startswith("view/")} == {
        "view/summary.parquet",
        "view/validation.json",
        "view/cscv.0.parquet",
        "view/cscv.2.parquet",
    }


def job_in(folder, listed):
    job = {
        "analysis_id": "pbo-test",
        "scope": {"subject_kind": "sweep", "subject_ids": ["sweep-1"]},
        "analyses": ["pbo"],
        "seed": "1",
        "sweep": listed,
    }
    (folder / "job.json").write_text(json.dumps(job | {"ssp_schema": 2}))
    return job


def test_the_child_writes_figures_that_pass_the_supervisor_s_check(tmp_path):
    folder, listed = one_scope(tmp_path)
    run(folder, job_in(folder, listed))
    found = checked(folder)
    assert (found["status"], found["figures"]) == ("complete", [HISTOGRAM, SCATTER])
    written = json.loads((folder / "figures" / f"{SCATTER}.json").read_text())
    assert typed_values(written["data"][0]["y"]) == [row[1] for row in ROWS]
    inputs = json.loads((folder / "manifest.json").read_text())["inputs"]
    assert {"view/validation.json", "view/cscv.parquet"} <= set(inputs)


def test_the_same_tables_give_the_same_bytes(tmp_path):
    folder, listed = one_scope(tmp_path)
    job = job_in(folder, listed)
    names = ["report.json", f"figures/{HISTOGRAM}.json", f"figures/{SCATTER}.json"]
    run(folder, job)
    assert checked(folder)["figures"] == [HISTOGRAM, SCATTER]
    first = [(folder / name).read_bytes() for name in names]
    run(folder, job)
    assert [(folder / name).read_bytes() for name in names] == first
