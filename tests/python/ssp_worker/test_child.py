import hashlib
import json
import subprocess
import sys

import plotly.graph_objects as go
import pyarrow.parquet as pq
import pytest
from builders import daily_view, write_view
from conftest import RESULTS, RUN_ID, SEED, copy_view, run_child, write_job

from ssp_worker.analyses import ANALYSES, Analysis
from ssp_worker.attribution_inputs import read_attributed
from ssp_worker.child import run
from ssp_worker.inputs import InputRefused
from ssp_worker.supervisor import environment

ITEM_FIELDS = {"value", "n", "ci", "method", "params", "seed", "unit"}
INPUTS = ["job.json", "view/view.json", "view/daily.parquet", "view/trades.parquet"]
AFTER_LOSS = "dependence.loss_after_loss"
FOLLOWS = "dependence_follows"
DRAWN = {"montecarlo": {"reps": 99}}
VARIED = [(day * 37) % 11 * 10_000 - 40_000 for day in range(30)]

FINALIZED = """
import atexit, runpy
atexit.register(print, "finalized")
runpy.run_module("ssp_worker.child", run_name="__main__", alter_sys=True)
"""


def report_of(folder):
    assert (folder / "report.json").is_file(), "the child wrote no report.json"
    return json.loads((folder / "report.json").read_text())


def outputs(folder):
    report_of(folder)
    names = ["report.json"]
    names += sorted(f"tables/{path.name}" for path in (folder / "tables").iterdir())
    names += sorted(f"figures/{path.name}" for path in (folder / "figures").iterdir())
    return {name: (folder / name).read_bytes() for name in names}


def test_a_view_gives_a_complete_report_with_its_items_table_and_figure(folder):
    write_job(folder)
    run(folder, json.loads((folder / "job.json").read_text()))
    report = report_of(folder)
    assert report["ssp_schema"] == 2
    assert report["status"] == "complete"
    assert report["scope"] == {
        "subject_kind": "run",
        "run_id": RUN_ID,
        "view": "base",
        "days_kept": 7,
        "days_removed": {"dte": 1},
        "days_gap": 2,
    }
    loss = report["items"][AFTER_LOSS]
    gap = report["items"]["dependence.loss_follows_loss"]
    assert set(loss) == set(gap) == ITEM_FIELDS
    assert (loss["n"], loss["seed"], loss["unit"]) == (2, None, "fraction")
    assert (loss["value"], loss["params"]["losses"], loss["params"]["days"]) == (
        0,
        0,
        2,
    )
    assert len(loss["ci"]) == 2
    assert (gap["value"], gap["n"]) == (pytest.approx(-2 / 3), 5)
    assert (report["tables"], report["figures"]) == ([FOLLOWS], [FOLLOWS])
    assert report["failed"] == [] and report["missing"] == {"figures": [], "tables": []}
    table = pq.ParquetFile(folder / "tables" / f"{FOLLOWS}.parquet")
    assert table.metadata.metadata[b"ssp_schema"] == b"2"
    assert table.read().column_names == [
        "after",
        "days",
        "losses",
        "share",
        "low",
        "high",
    ]
    figure = json.loads((folder / "figures" / f"{FOLLOWS}.json").read_text())
    assert figure.pop("ssp_schema") == 2
    go.Figure(figure)
    manifest = json.loads((folder / "manifest.json").read_text())
    for name in INPUTS:
        digest = hashlib.sha256((folder / name).read_bytes()).hexdigest()
        assert manifest["inputs"][name] == digest
    assert manifest["seed"] == SEED
    libraries = {"ssp-worker", "numpy", "scipy", "pyarrow", "plotly"}
    assert libraries <= set(manifest["versions"])
    assert set(manifest["wall_seconds"]) == {"dependence"}


def broken(view, rng, parameters):
    raise RuntimeError("no fit within 500 iterations")


BROKEN = Analysis("broken", ("broken.value",), ("broken",), ("broken",), broken)


def greedy(view, rng, parameters):
    raise MemoryError()


GREEDY = Analysis("greedy", ("greedy.value",), ("greedy",), ("greedy",), greedy)


def raised_by(call):
    try:
        call()
    except BaseException as error:
        return error
    return None


def test_an_analysis_that_raises_leaves_the_others_intact_and_the_report_partial(
    folder,
):
    job = write_job(folder, analyses=("broken", "dependence"))
    run(folder, job, {**ANALYSES, "broken": BROKEN})
    report = report_of(folder)
    assert report["status"] == "partial"
    assert report["items"]["broken.value"] == {
        "value": None,
        "error": "RuntimeError: no fit within 500 iterations",
    }
    assert report["items"][AFTER_LOSS]["value"] == 0
    assert report["failed"] == ["broken"]
    assert report["missing"] == {"figures": ["broken"], "tables": ["broken"]}
    assert (report["tables"], report["figures"]) == ([FOLLOWS], [FOLLOWS])
    assert (folder / "figures" / f"{FOLLOWS}.json").is_file()
    assert not (folder / "figures" / "broken.json").exists()


def test_an_analysis_stopped_by_its_memory_limit_is_named_and_the_others_written(
    folder,
):
    job = write_job(folder, analyses=("dependence", "greedy", "stability"))
    raised = raised_by(lambda: run(folder, job, {**ANALYSES, "greedy": GREEDY}))
    assert raised is None, f"run raised {raised!r}"
    report = report_of(folder)
    assert report["status"] == "partial"
    assert report["failed"] == ["greedy"]
    assert report["items"]["greedy.value"] == {
        "value": None,
        "error": "MemoryError: the analysis exceeded its memory limit, "
        "SSP_WORKER_MEMORY_MIB=4096",
    }
    assert report["items"][AFTER_LOSS]["value"] == 0
    assert "error" not in report["items"]["stability.cusum"]
    assert report["missing"] == {"figures": ["greedy"], "tables": ["greedy"]}
    assert (folder / "figures" / f"{FOLLOWS}.json").is_file()


def compressing(view, rng, parameters):
    raise OSError("ZSTD compression failed: Allocation error : not enough memory")


def test_an_analysis_out_of_memory_inside_a_library_is_named_its_memory_limit(folder):
    packed = Analysis("packed", ("packed.value",), ("packed",), (), compressing)
    job = write_job(folder, analyses=("dependence", "packed"))
    run(folder, job, {**ANALYSES, "packed": packed})
    report = report_of(folder)
    assert (report["status"], report["failed"]) == ("partial", ["packed"])
    assert report["items"]["packed.value"]["error"] == (
        "MemoryError: the analysis exceeded its memory limit, "
        "SSP_WORKER_MEMORY_MIB=4096"
    )


def drawn_view(folder):
    write_view(folder, daily_view(VARIED))
    return folder


def test_the_same_view_and_seed_give_byte_identical_outputs_in_two_processes(tmp_path):
    first, second = drawn_view(tmp_path / "first"), drawn_view(tmp_path / "second")
    for folder in (first, second):
        write_job(
            folder,
            analyses=("montecarlo", "dependence"),
            folder="/app/data/users/u/runs/r/analysis/base",
            parameters=DRAWN,
        )
        ran = run_child(folder)
        assert ran.returncode == 0, ran.stderr
    assert outputs(first) == outputs(second)
    manifests = [json.loads((f / "manifest.json").read_text()) for f in (first, second)]
    for manifest in manifests:
        manifest.pop("wall_seconds")
    assert manifests[0] == manifests[1]


def test_another_seed_draws_other_paths_of_the_same_days(tmp_path):
    first, second = drawn_view(tmp_path / "first"), drawn_view(tmp_path / "second")
    write_job(first, analyses=("montecarlo",), parameters=DRAWN)
    write_job(second, analyses=("montecarlo",), seed="1", parameters=DRAWN)
    for folder in (first, second):
        run(folder, json.loads((folder / "job.json").read_text()))
    reports = [report_of(f) for f in (first, second)]
    final = [report["items"]["montecarlo.days.final_pnl"] for report in reports]
    assert [item["seed"] for item in final] == [SEED, "1"]
    assert [item["n"] for item in final] == [30, 30]
    tables = [
        (f / "tables" / "montecarlo.parquet").read_bytes() for f in (first, second)
    ]
    assert tables[0] != tables[1]


def test_a_refused_child_leaves_before_arrow_can_hold_its_exit(folder):
    write_job(folder)
    (folder / "view" / "daily.parquet").unlink()
    ran = subprocess.run(
        [sys.executable, "-I", "-c", FINALIZED, str(folder)],
        cwd=folder,
        env=environment(folder),
        capture_output=True,
        text=True,
        timeout=120,
    )
    assert ran.returncode == 4
    assert "finalized" not in ran.stdout
    last = ran.stderr.strip().splitlines()[-1]
    assert last == f"input refused: {folder / 'view' / 'daily.parquet'} is missing"


def test_a_missing_input_exits_4_naming_it_and_writes_no_report(folder):
    write_job(folder)
    (folder / "view" / "daily.parquet").unlink()
    ran = run_child(folder)
    assert ran.returncode == 4
    last = ran.stderr.strip().splitlines()[-1]
    assert last == f"input refused: {folder / 'view' / 'daily.parquet'} is missing"
    assert not (folder / "report.json").exists()


@pytest.mark.parametrize(
    ("changed", "named"),
    [
        ({"analyses": ["regimes"]}, "regimes"),
        ({"scope": {"subject_kind": "sweep", "sweep_id": "s"}}, "sweep"),
        ({"ssp_schema": 1}, "ssp_schema 1"),
    ],
)
def test_a_job_the_child_cannot_do_exits_4_naming_why(folder, changed, named):
    write_job(folder, **changed)
    ran = run_child(folder)
    assert ran.returncode == 4, ran.stderr
    assert named in ran.stderr.strip().splitlines()[-1]
    assert not (folder / "report.json").exists()


def test_the_manifest_hashes_the_market_table_the_job_lists(folder):
    table = RESULTS / "market" / "daily" / "NIFTY.parquet"
    job = write_job(folder, market={"name": "NIFTY", "path": str(table), "closed": []})
    run(folder, job)
    manifest = json.loads((folder / "manifest.json").read_text())
    digest = hashlib.sha256(table.read_bytes()).hexdigest()
    assert manifest["inputs"]["market/daily/NIFTY.parquet"] == digest


@pytest.mark.parametrize("market", ["NIFTY", {"name": "NIFTY"}, {"path": "a.parquet"}])
def test_a_market_entry_that_names_no_table_is_refused(folder, market):
    job = write_job(folder, market=market)
    with pytest.raises(InputRefused, match="market"):
        run(folder, job)


@pytest.mark.parametrize("closed", [None, "2026-10-20", [20261020], ["20 Oct"]])
def test_a_market_entry_without_its_closed_days_is_refused(folder, closed):
    table = str(RESULTS / "market" / "daily" / "NIFTY.parquet")
    market = {"name": "NIFTY", "path": table}
    job = write_job(
        folder, market=market | ({} if closed is None else {"closed": closed})
    )
    with pytest.raises(InputRefused, match="closed"):
        run(folder, job)


NSE_HOURS = {
    "exchange": "NSE",
    "open": "09:15:00",
    "close": "15:30:00",
    "effective_from": "2024-10-01",
    "on_date": None,
}


def test_the_session_hours_a_job_lists_reach_the_view_and_none_listed_stay_none(
    folder,
):
    table = str(RESULTS / "market" / "daily" / "NIFTY.parquet")
    market = {"name": "NIFTY", "path": table, "closed": []}
    assert read_attributed(folder, market).hours is None
    (found,) = read_attributed(folder, market | {"sessions": [NSE_HOURS]}).hours
    assert (found.exchange, found.open.isoformat(), found.close.isoformat()) == (
        "NSE",
        "09:15:00",
        "15:30:00",
    )
    assert (found.effective_from.isoformat(), found.on_date) == ("2024-10-01", None)


@pytest.mark.parametrize(
    "sessions", ["09:15", [{"exchange": "NSE"}], [NSE_HOURS | {"open": "9.15"}]]
)
def test_session_hours_that_do_not_read_are_refused(folder, sessions):
    table = str(RESULTS / "market" / "daily" / "NIFTY.parquet")
    market = {"name": "NIFTY", "path": table, "closed": [], "sessions": sessions}
    with pytest.raises(InputRefused, match="session hours"):
        read_attributed(folder, market)


def test_a_listed_market_table_that_is_missing_is_refused_naming_it(folder, tmp_path):
    path = str(tmp_path / "NIFTY.parquet")
    job = write_job(folder, market={"name": "NIFTY", "path": path})
    with pytest.raises(InputRefused, match="NIFTY.parquet is missing"):
        run(folder, job)


def ruin_of(folder, **changed):
    job = write_job(
        folder,
        analyses=("montecarlo",),
        parameters={"montecarlo": {"reps": 50, "ruin_level": 0.9}},
        **changed,
    )
    run(folder, job)
    return report_of(folder)["items"]["montecarlo.days.ruin"]


def test_the_strategy_s_ruin_level_in_job_json_is_the_level_measured_and_named(folder):
    assert ruin_of(folder, ruin_level=0.25)["params"]["ruin_level"] == 0.25


@pytest.mark.parametrize("changed", [{}, {"ruin_level": None}])
def test_with_no_level_set_ruin_is_equity_reaching_zero_and_a_request_cannot_change_it(
    folder, changed
):
    assert ruin_of(folder, **changed)["params"]["ruin_level"] == 1.0


@pytest.mark.parametrize("level", [0, 1.5, "0.5"])
def test_a_level_outside_zero_to_one_refuses_the_job(folder, level):
    with pytest.raises(InputRefused, match="ruin_level"):
        ruin_of(folder, ruin_level=level)
