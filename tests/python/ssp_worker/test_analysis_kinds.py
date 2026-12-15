import json

import pytest
from conftest import analysis_row, job_row, queue_analysis, set_limit
from test_supervisor import drive, ended, supervisor

from ssp_worker.analyses import ANALYSES, SWEEP_FULL, WALK_FORWARD_FULL
from ssp_worker.job_record import analyses_of

SWEEP = {"kind": "grid"}
WALKED = {"kind": "walk_forward"}


@pytest.mark.parametrize(
    "kind, sweep",
    [
        ("full", None),
        ("validation", None),
        ("monte_carlo", None),
        ("regimes", None),
        ("attribution", None),
        ("smile", None),
        ("margin", None),
        ("full", SWEEP),
        ("validation", SWEEP),
        ("full", WALKED),
        ("validation", WALKED),
    ],
)
def test_every_kind_the_api_takes_names_analyses_the_child_has(kind, sweep):
    names = analyses_of({"kind": kind}, sweep)
    assert names
    assert [name for name in names if name not in ANALYSES] == []


def test_the_attribution_scores_the_adjustments_from_the_same_market_read():
    assert analyses_of({"kind": "attribution"}, None) == ["attribution", "holding"]
    assert "holding" not in analyses_of({"kind": "full"}, None)


def test_a_sweep_s_validation_leaves_out_only_its_charts():
    found = analyses_of({"kind": "validation"}, SWEEP)
    assert found == [name for name in SWEEP_FULL if name != "sweep_charts"]


def test_a_walk_forward_s_validation_is_its_whole_suite():
    assert analyses_of({"kind": "validation"}, WALKED) == list(WALK_FORWARD_FULL)


def test_a_run_s_monte_carlo_asked_for_by_name_finishes(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path, kind="monte_carlo")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    row = job_row(database, queued.job)
    assert (row["status"], row["error"]) == ("done", None)
    assert analysis_row(database, queued.analysis)["status"] == "done"
    record = json.loads((queued.folder / "job.json").read_text())
    assert record["analyses"] == ["montecarlo"]
