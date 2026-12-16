import json

import pytest
from builders import (
    known_paths,
    known_pbo,
    trial_of,
    unknown_figure,
    write_cscv,
    write_paths,
    write_sweep,
    write_validation,
)

from ssp_worker.analyses import cpcv_paths
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.pbo import HISTOGRAM, PROBABILITY, SCATTER, compute
from ssp_worker.child import run
from ssp_worker.sweep_inputs import read_sweep
from ssp_worker.report import checked, figure_spec

NOTE = (
    "unpurged: this strategy carries positions, and the daily series can drop whole "
    "sessions but never one trade"
)
DRAWN = NOTE.replace(", and", ",<br>and")
ROWS = [(0.9, -0.4, -1.0), (0.7, 0.0, 0.0), (0.4, 0.3, 1.0), (0.2, 0.6, 2.0)]
PBO = known_pbo(0.25, 2, 4)
SCOPE = {"subject_kind": "sweep", "subject_ids": ["sweep-1"]}


def folder_of(tmp_path, kind="grid"):
    folder = tmp_path / "base"
    trials = [trial_of(0, [1, 2]), trial_of(1, [3, 4])]
    return folder, write_sweep(folder, trials, tmp_path / "runs", kind)


def analysed(tmp_path, carries, pbo=PBO, windows=(None,)):
    folder, listed = folder_of(tmp_path)
    write_validation(folder, [(window, pbo) for window in windows], carries=carries)
    if pbo["unknown"] is None:
        for window in windows:
            write_cscv(folder, ROWS, window)
    return compute(read_sweep(folder, listed), Seeded("1", None), {})


def layout_of(output, name):
    return figure_spec(output.figures[name])["layout"]


def subtitle_of(output, name):
    return layout_of(output, name)["title"].get("subtitle", {}).get("text")


def test_a_carrying_strategy_s_item_says_it_is_unpurged(tmp_path):
    found = analysed(tmp_path, True).items[PROBABILITY]
    assert found["params"].get("reading") == NOTE


@pytest.mark.parametrize("name", [HISTOGRAM, SCATTER])
def test_both_figures_of_a_carrying_strategy_say_so(tmp_path, name):
    assert subtitle_of(analysed(tmp_path, True), name) == DRAWN


@pytest.mark.parametrize("name", [HISTOGRAM, SCATTER])
def test_the_note_clears_the_label_over_the_plot(tmp_path, name):
    assert layout_of(analysed(tmp_path, True), name).get("margin") == {"t": 130}


@pytest.mark.parametrize("carries", [False, None], ids=["intraday", "kept before"])
def test_with_no_claim_that_it_carries_nothing_is_said(tmp_path, carries):
    output = analysed(tmp_path, carries)
    assert "reading" not in output.items[PROBABILITY]["params"]
    for name in (HISTOGRAM, SCATTER):
        assert subtitle_of(output, name) is None
        assert "margin" not in layout_of(output, name)


def test_a_kept_file_with_no_key_reads_exactly_as_an_intraday_sweep(tmp_path):
    kept = analysed(tmp_path / "kept", None)
    intraday = analysed(tmp_path / "intraday", False)
    assert kept.items == intraday.items
    for name in (HISTOGRAM, SCATTER):
        assert figure_spec(kept.figures[name]) == figure_spec(intraday.figures[name])


def test_the_note_changes_no_number_of_pbo(tmp_path):
    marked = analysed(tmp_path / "marked", True)
    plain = analysed(tmp_path / "plain", False)
    found, base = marked.items[PROBABILITY], plain.items[PROBABILITY]
    assert (found["value"], found["n"]) == (base["value"], base["n"]) == (0.25, 4)
    said = {key: value for key, value in found["params"].items() if key != "reading"}
    assert said == base["params"]
    for name in (HISTOGRAM, SCATTER):
        drawn = figure_spec(marked.figures[name])["data"]
        assert drawn == figure_spec(plain.figures[name])["data"]


def test_an_unknown_pbo_has_nothing_to_mark(tmp_path):
    unknown = unknown_figure("too_few_sessions")
    output = analysed(tmp_path, True, unknown)
    found = output.items[PROBABILITY]
    assert found["value"] is None
    assert "reading" not in found["params"]
    assert output.figures == {}


def test_each_window_of_a_carrying_walk_forward_says_so(tmp_path):
    output = analysed(tmp_path, True, windows=(0, 2))
    for window in (0, 2):
        found = output.items[f"{PROBABILITY}.{window}"]
        assert found["params"].get("reading") == NOTE
        assert subtitle_of(output, f"{HISTOGRAM}_{window}") == DRAWN
        assert subtitle_of(output, f"{SCATTER}_{window}") == DRAWN


def test_a_known_cpcv_of_an_intraday_sweep_stays_as_it_was(tmp_path):
    folder, listed = folder_of(tmp_path)
    write_validation(
        folder, [(None, PBO)], {None: known_paths(0.5, 4, 6)}, carries=False
    )
    write_cscv(folder, ROWS)
    write_paths(folder, [0.1, 0.2, 0.3, 0.5, 0.7, 0.9])
    output = cpcv_paths.compute(read_sweep(folder, listed), Seeded("1", None), {})
    assert "reading" not in output.items[cpcv_paths.MEDIAN]["params"]
    assert subtitle_of(output, cpcv_paths.HISTOGRAM) is None


def test_the_child_writes_marked_figures_the_supervisor_passes(tmp_path):
    folder, listed = folder_of(tmp_path)
    write_validation(folder, [(None, PBO)], carries=True)
    write_cscv(folder, ROWS)
    job = {
        "analysis_id": "pbo-note",
        "scope": SCOPE,
        "analyses": ["pbo"],
        "seed": "1",
        "sweep": listed,
    }
    (folder / "job.json").write_text(json.dumps(job | {"ssp_schema": 2}))
    run(folder, job)
    found = checked(folder)
    assert (found["status"], found["figures"]) == ("complete", [HISTOGRAM, SCATTER])
    written = json.loads((folder / "figures" / f"{SCATTER}.json").read_text())
    assert written["layout"]["title"].get("subtitle") == {"text": DRAWN}
