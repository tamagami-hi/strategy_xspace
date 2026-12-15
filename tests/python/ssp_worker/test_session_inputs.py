import json

import pytest
from builders import view_of

from ssp_worker.inputs import InputRefused
from ssp_worker.session_inputs import (
    FILL_TICKS_FILE,
    SESSION_DTE_FILE,
    read_fill_ticks,
    read_session_dte,
)


def test_a_view_without_the_file_keeps_calendar_dte(tmp_path):
    view = view_of([])
    assert read_session_dte(tmp_path, view) is view


def test_the_file_is_read_and_hashed_with_the_view(tmp_path):
    (tmp_path / "view").mkdir()
    found = {"days": {"2025-01-31": 2}, "trades": {"1": 2}, "ssp_schema": 1}
    (tmp_path / SESSION_DTE_FILE).write_text(json.dumps(found))
    read = read_session_dte(tmp_path, view_of([]))
    assert read.session_dte == {"days": {"2025-01-31": 2}, "trades": {"1": 2}}
    assert SESSION_DTE_FILE in read.hashes


def test_a_file_without_days_and_trades_is_refused(tmp_path):
    (tmp_path / "view").mkdir()
    (tmp_path / SESSION_DTE_FILE).write_text(json.dumps({"days": {}, "ssp_schema": 1}))
    with pytest.raises(InputRefused, match="names no days and trades"):
        read_session_dte(tmp_path, view_of([]))


def test_a_view_without_fill_ticks_reads_none(tmp_path):
    view = view_of([])
    assert read_fill_ticks(tmp_path, view) is view


def test_fill_ticks_are_read_by_fill_id_and_hashed_with_the_view(tmp_path):
    (tmp_path / "view").mkdir()
    found = {"ticks": {"1": 5, "2": 10}, "ssp_schema": 1}
    (tmp_path / FILL_TICKS_FILE).write_text(json.dumps(found))
    read = read_fill_ticks(tmp_path, view_of([]))
    assert read.fill_ticks == {1: 5, 2: 10}
    assert FILL_TICKS_FILE in read.hashes


@pytest.mark.parametrize(
    "ticks", [None, [], {"x": 5}, {"1": 0}, {"1": 2.5}, {"1": "5"}]
)
def test_fill_ticks_that_are_not_whole_paise_by_fill_id_are_refused(tmp_path, ticks):
    (tmp_path / "view").mkdir()
    (tmp_path / FILL_TICKS_FILE).write_text(
        json.dumps({"ticks": ticks, "ssp_schema": 1})
    )
    with pytest.raises(InputRefused, match="names no tick by fill"):
        read_fill_ticks(tmp_path, view_of([]))
