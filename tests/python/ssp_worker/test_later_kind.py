from conftest import analysis_row, job_row, queue_analysis, set_limit
from test_supervisor import drive, ended, supervisor


def test_an_analysis_of_a_kind_a_later_release_added_fails_naming_it_and_the_next_runs(
    database, tmp_path
):
    set_limit(database, 2)
    later = queue_analysis(database, tmp_path, kind="a_later_kind")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, later.job))
    row = job_row(database, later.job)
    assert row["status"] == "failed"
    assert "not built: a_later_kind" in row["error"]
    assert analysis_row(database, later.analysis)["status"] == "failed"
    known = queue_analysis(database, tmp_path, kind="monte_carlo")
    drive(worker, ended(database, known.job))
    assert job_row(database, known.job)["status"] == "done"
