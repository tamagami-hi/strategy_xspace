import json
import shutil
from datetime import date

import pyarrow.parquet as pq
import pytest
from conftest import RESULTS, run_child, write_job

from ssp_worker.attribution_inputs import DAYS_FILE, read_attributed
from ssp_worker.held_on_inputs import HELD_ON, HELD_ON_FILE, read_held_on
from ssp_worker.inputs import InputRefused, read_view

ATTRIBUTED = RESULTS / "run" / "analysis" / "base-attribution"


@pytest.fixture
def attributed(tmp_path):
    return shutil.copytree(ATTRIBUTED, tmp_path / "base-attribution")


def plain(row):
    return row | {"date": row["date"].isoformat()}


def test_the_held_on_prices_read_with_the_columns_and_values_ssp_core_writes(
    written, attributed
):
    view = read_held_on(attributed, read_view(attributed))
    found = [(field.name, field.type) for field in view.held_on.schema]
    assert found == list(HELD_ON)
    rows = [plain(row) for row in view.held_on.to_pylist()]
    assert rows == written[f"run/analysis/base-attribution/{HELD_ON_FILE}"]
    assert view.hashes[HELD_ON_FILE]


def test_a_view_with_no_held_on_prices_reads_as_before(attributed):
    (attributed / HELD_ON_FILE).unlink()
    view = read_view(attributed)
    assert read_held_on(attributed, view) is view


def test_held_on_prices_of_other_columns_are_refused(attributed):
    path = attributed / HELD_ON_FILE
    changed = pq.read_table(path).drop_columns(["price_basis"])
    pq.write_table(changed.replace_schema_metadata({"ssp_schema": "2"}), path)
    with pytest.raises(InputRefused, match="columns"):
        read_held_on(attributed, read_view(attributed))


def test_the_attribution_job_scores_the_adjustments_and_hashes_the_prices(attributed):
    view = read_attributed(attributed)
    assert view.attribution is not None
    write_job(attributed, analyses=("attribution", "holding"), kind="attribution")
    ran = run_child(attributed)
    assert ran.returncode == 0, ran.stderr
    manifest = json.loads((attributed / "manifest.json").read_text())
    assert HELD_ON_FILE in manifest["inputs"]
    report = json.loads((attributed / "report.json").read_text())
    found = report["items"]["holding.over_holding_on"]
    assert found["value"] is None
    assert found["params"]["reason"] == (
        "the run keeps no decision log to name its adjustments"
    )


def test_a_split_s_own_file_says_whose_iv_its_minutes_are_on(attributed):
    path = attributed / DAYS_FILE
    split = pq.read_table(path)
    for noted, read in [({}, None), ({"minutes_iv": "own"}, "own")]:
        marked = {"ssp_schema": "2"} | noted
        pq.write_table(split.replace_schema_metadata(marked), path)
        assert read_attributed(attributed).attribution.minutes_iv == read


@pytest.mark.parametrize(
    ("noted", "time_by", "days"),
    [
        ({}, None, frozenset()),
        ({"time_by": "market_clock"}, "market_clock", frozenset()),
        (
            {"time_by": "market_clock", "calendar_days": "2026-10-26,2026-10-28"},
            "market_clock",
            frozenset({date(2026, 10, 26), date(2026, 10, 28)}),
        ),
    ],
)
def test_a_split_s_own_file_says_by_what_its_time_was_told(
    attributed, noted, time_by, days
):
    path = attributed / DAYS_FILE
    split = pq.read_table(path)
    pq.write_table(split.replace_schema_metadata({"ssp_schema": "2"} | noted), path)
    read = read_attributed(attributed).attribution
    assert (read.time_by, read.calendar_days) == (time_by, days)
