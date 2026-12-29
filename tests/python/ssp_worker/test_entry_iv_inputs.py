import json
import shutil
import uuid

import psycopg
import pyarrow.parquet as pq
import pytest
from conftest import RESULTS, job_row, queue_analysis, run_child, set_limit, write_job
from psycopg.types.json import Jsonb
from test_supervisor import drive, ended, seed_run, supervisor

from ssp_worker.entry_iv_inputs import ENTRY_IV, read_entry_iv, read_run_kept
from ssp_worker.inputs import InputRefused, RunKept, read_view

FIXTURE = RESULTS / "run" / "entry_iv.parquet"


def test_the_run_s_entry_ivs_read_with_the_columns_ssp_core_writes(written, folder):
    view = read_entry_iv(str(FIXTURE), read_view(folder))
    found = [(field.name, field.type) for field in view.entry_iv.schema]
    assert found == list(ENTRY_IV)
    assert view.entry_iv.to_pylist() == written["run/entry_iv.parquet"]
    assert view.entry_iv.to_pylist()[1]["atm_iv"] is None
    assert view.hashes["entry_iv.parquet"]


def test_no_entry_iv_listed_leaves_the_view_without_one(folder):
    view = read_view(folder)
    assert read_entry_iv(None, view) is view


def test_an_entry_iv_file_of_other_columns_is_refused(folder, tmp_path):
    other = tmp_path / "entry_iv.parquet"
    changed = pq.read_table(FIXTURE).drop_columns(["fill_id"])
    pq.write_table(changed.replace_schema_metadata({"ssp_schema": "2"}), other)
    with pytest.raises(InputRefused, match="columns"):
        read_entry_iv(str(other), read_view(folder))


def test_the_child_reads_the_entry_iv_job_json_lists_and_hashes_it(folder):
    write_job(folder, analyses=("options",), entry_iv=str(FIXTURE))
    ran = run_child(folder)
    assert ran.returncode == 0, ran.stderr
    manifest = json.loads((folder / "manifest.json").read_text())
    assert "entry_iv.parquet" in manifest["inputs"]


def test_the_supervisor_lists_the_run_s_entry_ivs_for_the_options(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    run_folder = queued.folder.parent.parent
    shutil.copy(FIXTURE, run_folder / "entry_iv.parquet")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    job = json.loads((queued.folder / "job.json").read_text())
    assert job["entry_iv"] == str(run_folder / "entry_iv.parquet")


def test_a_kind_without_a_hold_s_variance_lists_no_entry_iv(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path, kind="regimes")
    shutil.copy(FIXTURE, queued.folder.parent.parent / "entry_iv.parquet")
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    job = json.loads((queued.folder / "job.json").read_text())
    assert "entry_iv" not in job
    assert "run_kept" not in job


def test_a_run_made_before_ana_41_lists_no_entry_iv(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert "entry_iv" not in json.loads((queued.folder / "job.json").read_text())


CANDLES = {"path": "close", "slippage_paise": 5, "iv": None}


def made_a_trial(database, run) -> None:
    seed_run(database, run, {"type": "index", "name": "NIFTY"})
    with psycopg.connect(database, autocommit=True) as connection:
        owner, strategy = connection.execute(
            "select owner_id, strategy_id from runs where id = %s", (run,)
        ).fetchone()
        sweep = uuid.uuid4()
        connection.execute(
            "insert into sweeps (id, owner_id, strategy_id, strategy_version, kind, "
            "search, parameters, objective, run_fields, trials_total, trials_done, "
            "status) values (%s, %s, %s, 1, 'grid', 'grid', %s, 'net_pnl', %s, 1, 1, "
            "'done')",
            (sweep, owner, strategy, Jsonb({}), Jsonb({})),
        )
        connection.execute(
            "update runs set sweep_id = %s, data_mode = 'ohlc', candles = %s "
            "where id = %s",
            (sweep, Jsonb(CANDLES), run),
        )


def test_the_supervisor_tells_the_options_the_run_is_a_trial_and_its_candles(
    database, tmp_path
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    made_a_trial(database, queued.run)
    worker = supervisor(database, tmp_path)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    job = json.loads((queued.folder / "job.json").read_text())
    assert job.get("run_kept") == {"trial": True, "candles": CANDLES}


def test_the_child_reads_what_the_run_kept(folder):
    view = read_run_kept({"trial": True, "candles": CANDLES}, read_view(folder))
    assert view.run_kept == RunKept(trial=True, candles=True, iv=None)
    named = {"trial": False, "candles": CANDLES | {"iv": "black76"}}
    assert read_run_kept(named, view).run_kept == RunKept(False, True, "black76")
    chosen = {"trial": False, "candles": CANDLES | {"iv": None, "entry_iv": "own"}}
    assert read_run_kept(chosen, view).run_kept == RunKept(False, True, "own")
    both = {"trial": False, "candles": CANDLES | {"iv": "black76", "entry_iv": "fyers"}}
    assert read_run_kept(both, view).run_kept == RunKept(False, True, "fyers")
    per_second = read_run_kept({"trial": False, "candles": None}, view)
    assert per_second.run_kept == RunKept(trial=False, candles=False, iv=None)
    assert read_run_kept(None, view) is view


@pytest.mark.parametrize(
    "found",
    [
        [],
        {"trial": "yes", "candles": None},
        {"trial": True, "candles": 1},
        {"trial": True, "candles": {"iv": None, "entry_iv": 1}},
    ],
)
def test_what_the_run_kept_in_another_shape_is_refused(folder, found):
    with pytest.raises(InputRefused, match="run_kept"):
        read_run_kept(found, read_view(folder))
