import json

import pytest
from conftest import job_row, queue_analysis, set_limit
from test_supervisor import drive, ended, seed_run, supervisor

from ssp_worker.jobs import resolved_ruin_level

INDEX = {"type": "index", "name": "NIFTY"}
DECLARED = {"ruin": {"value": 0.4, "sweep": {"values": [0.3, 0.4]}}}


def ran(database, data, document=None, chosen=None):
    set_limit(database, 2)
    queued = queue_analysis(database, data)
    seed_run(database, queued.run, INDEX, document, chosen)
    worker = supervisor(database, data)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    return queued


def job_of(queued):
    return json.loads((queued.folder / "job.json").read_text())


def ruin_of(queued):
    report = json.loads((queued.folder / "report.json").read_text())
    return report["items"]["montecarlo.days.ruin"]


@pytest.mark.parametrize(
    ("level", "declared", "chosen", "expected"),
    [
        (None, None, None, None),
        (0.25, None, None, 0.25),
        (1, None, None, 1),
        ({"param": "ruin"}, DECLARED, None, 0.4),
        ({"param": "ruin"}, DECLARED, {}, 0.4),
        ({"param": "ruin"}, DECLARED, {"ruin": 0.3}, 0.3),
        ({"param": "ruin"}, DECLARED, {"other": 0.3}, 0.4),
        (0.25, DECLARED, {"ruin": 0.3}, 0.25),
    ],
)
def test_the_level_is_the_trial_s_value_then_the_declared_one(
    level, declared, chosen, expected
):
    assert resolved_ruin_level(level, declared, chosen) == expected


@pytest.mark.parametrize("declared", [None, {}, {"ruin": {}}, {"other": {"value": 1}}])
def test_a_reference_that_resolves_to_nothing_is_passed_on_never_read_as_none(declared):
    reference = {"param": "ruin"}
    assert resolved_ruin_level(reference, declared, None) == reference


def test_a_strategy_s_own_level_reaches_the_job_and_the_result_names_it(
    database, tmp_path
):
    queued = ran(database, tmp_path, {"ruin_level": 0.25})
    assert job_row(database, queued.job)["status"] == "done"
    assert job_of(queued)["ruin_level"] == 0.25
    assert ruin_of(queued)["params"]["ruin_level"] == 0.25


@pytest.mark.parametrize("document", [None, {"ruin_level": None}])
def test_a_strategy_that_sets_none_is_measured_at_equity_reaching_zero(
    database, tmp_path, document
):
    queued = ran(database, tmp_path, document)
    assert job_of(queued)["ruin_level"] is None
    assert ruin_of(queued)["params"]["ruin_level"] == 1.0


def test_a_level_given_by_a_parameter_is_its_declared_value(database, tmp_path):
    document = {"ruin_level": {"param": "ruin"}, "parameters": DECLARED}
    queued = ran(database, tmp_path, document)
    assert job_of(queued)["ruin_level"] == 0.4
    assert ruin_of(queued)["params"]["ruin_level"] == 0.4


def test_a_trial_is_measured_at_its_own_value_of_a_swept_level(database, tmp_path):
    document = {"ruin_level": {"param": "ruin"}, "parameters": DECLARED}
    queued = ran(database, tmp_path, document, {"ruin": 0.3})
    assert ruin_of(queued)["params"]["ruin_level"] == 0.3


def test_a_level_that_cannot_be_resolved_fails_the_job_naming_it(database, tmp_path):
    queued = ran(database, tmp_path, {"ruin_level": {"param": "gone"}})
    row = job_row(database, queued.job)
    assert row["status"] == "failed"
    assert "ruin_level" in row["error"]
