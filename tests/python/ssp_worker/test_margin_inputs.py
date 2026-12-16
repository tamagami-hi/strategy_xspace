import hashlib
import json
import shutil

import pytest
from conftest import RESULTS

from ssp_worker.inputs import InputRefused, read_view
from ssp_worker.margin_inputs import STORED_FILE, read_margin

MARGIN_VIEW = RESULTS / "run" / "analysis" / "base-margin"


@pytest.fixture
def margined(tmp_path):
    return shutil.copytree(MARGIN_VIEW, tmp_path / "base-margin")


def stored_as(folder, record):
    data = json.dumps(record).encode()
    (folder / STORED_FILE).write_bytes(data)
    return hashlib.sha256(data).hexdigest()


def test_the_span_folder_s_first_and_last_stored_days_are_read_beside_the_margin(
    margined,
):
    record = {"ssp_schema": 2, "stored_from": "2026-09-01", "stored_to": "2026-11-27"}
    digest = stored_as(margined, record)
    view = read_margin(margined, read_view(margined))
    assert view.margin.stored == {
        "stored_from": "2026-09-01",
        "stored_to": "2026-11-27",
    }
    assert view.hashes[STORED_FILE] == digest


def test_a_span_folder_with_no_day_reads_as_unknown_dates(margined):
    stored_as(margined, {"ssp_schema": 2, "stored_from": None, "stored_to": None})
    view = read_margin(margined, read_view(margined))
    assert view.margin.stored == {"stored_from": None, "stored_to": None}


def test_a_margin_written_before_the_stored_days_reads_with_none(margined):
    view = read_margin(margined, read_view(margined))
    assert view.margin.stored is None
    assert STORED_FILE not in view.hashes


@pytest.mark.parametrize(
    "record, said",
    [
        ({"ssp_schema": 2, "stored_from": "01-09-2026", "stored_to": None}, "a date"),
        ({"ssp_schema": 2, "stored_from": "2026-09-01"}, "stored_to"),
        ({"ssp_schema": 1, "stored_from": None, "stored_to": None}, "ssp_schema 1"),
    ],
)
def test_a_stored_days_file_it_cannot_read_refuses_the_job(margined, record, said):
    stored_as(margined, record)
    with pytest.raises(InputRefused, match=said):
        read_margin(margined, read_view(margined))
