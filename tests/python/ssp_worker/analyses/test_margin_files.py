import json
import shutil
from datetime import date

import numpy as np
import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from conftest import RESULTS, write_job

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.margin import (
    DAYS,
    FILES,
    HELD,
    NAME,
    PEAK,
    STACK,
    UNKNOWN,
    compute,
)
from ssp_worker.attribution_inputs import read_attributed
from ssp_worker.child import run
from ssp_worker.inputs import InputRefused
from ssp_worker.margin_inputs import RECORD_FILE, ROWS_FILE, read_margin

NONE = Seeded("1", np.random.default_rng(1))
WRITTEN = RESULTS / "run" / "analysis" / "base-margin"


@pytest.fixture
def folder(tmp_path):
    copied = tmp_path / "base-margin"
    shutil.copytree(WRITTEN, copied)
    return copied


def read(folder):
    return read_margin(folder, read_attributed(folder))


def test_the_files_ssp_core_writes_read_with_their_values(folder):
    view = read(folder)
    assert {ROWS_FILE, RECORD_FILE, "view/daily.parquet"} <= set(view.hashes)
    out = compute(view, NONE, {})
    rows = out.tables[DAYS].to_pylist()
    assert [row["date"].day for row in rows] == [12, 13, 15]
    assert [row["margin"] for row in rows] == [15_242_500, 6_006_740_000, None]
    assert [row["net_pnl"] for row in rows] == [412_350, -198_700, 251_900]
    assert "end-of-day file stood in" in rows[0]["note"]
    assert "the files were stored only in part" in rows[1]["note"]
    assert "a long option was carried" in rows[1]["note"]
    assert rows[2]["note"] == (
        "unknown: NIFTY 2026-10-27 24050 CE is not in nsccl.20261015.i1; "
        "NIFTY 2026-10-27 24000 CE has no exposure margin rate"
    )
    files = out.tables[FILES].to_pylist()
    assert [row["days"] for row in files] == [3, 2, 1]
    assert files[2]["sha256"] is None
    notes = [row["note"] for row in files]
    assert notes == ["", "the files were stored only in part", ""]
    assert out.items[PEAK]["value"] is None
    assert (out.items[HELD]["value"], out.items[UNKNOWN]["value"]) == (3, 1)


def test_a_folder_with_no_margin_leaves_the_view_as_it_is():
    view = read(RESULTS / "run" / "analysis" / "base")
    assert view.margin is None


def test_a_table_of_other_columns_is_refused(folder):
    table = pa.table({"date": [date(2026, 10, 12)]})
    marked = table.replace_schema_metadata({"ssp_schema": "2"})
    pq.write_table(marked, folder / ROWS_FILE)
    with pytest.raises(InputRefused, match="columns are not ssp_schema 2"):
        read(folder)


def test_a_record_of_other_keys_is_refused(folder):
    path = folder / RECORD_FILE
    path.write_text(json.dumps(json.loads(path.read_text()) | {"extra": 1}))
    with pytest.raises(InputRefused, match="margin.json differs .* in: extra"):
        read(folder)


def test_the_child_runs_it_twice_over_rust_s_folder_and_writes_the_same(folder):
    job = write_job(folder, analyses=(NAME,), kind=NAME)
    report = run(folder, job)
    assert report["status"] == "complete"
    assert report["tables"] == sorted([DAYS, FILES])
    assert report["figures"] == [STACK]
    manifest = json.loads((folder / "manifest.json").read_text())
    assert {ROWS_FILE, RECORD_FILE} <= set(manifest["inputs"])
    first = (folder / "report.json").read_bytes()
    run(folder, job)
    assert (folder / "report.json").read_bytes() == first
