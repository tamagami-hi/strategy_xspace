import json

import pytest
from tools.fyers.store import Checkpoints, ErrorLog, file_for


def test_a_kept_answer_is_found_again_by_a_later_run(tmp_path):
    first = Checkpoints(tmp_path)
    body = {"s": "ok", "candles": [[1788240600, 1, 1, 1, 1, 0]]}
    first.keep("spot/NSE:NIFTY50-INDEX/2026-08-18/2026-11-25", body)
    later = Checkpoints(tmp_path)
    assert later.answer("spot/NSE:NIFTY50-INDEX/2026-08-18/2026-11-25") == body
    assert later.answer("spot/NSE:NIFTY50-INDEX/2026-11-26/2026-11-30") is None


def test_each_checkpoint_records_its_status_and_candle_count(tmp_path):
    store = Checkpoints(tmp_path)
    store.keep(
        "expired/NSE:NIFTY2690125000CE/2026-08-25/2026-09-01",
        {"s": "no_data", "candles": []},
    )
    (entry,) = store.entries()
    assert entry["s"] == "no_data"
    assert entry["candles"] == 0
    assert (
        entry["file"] == "raw/expired/NSE_NIFTY2690125000CE/2026-08-25/2026-09-01.json"
    )


def test_a_torn_last_line_leaves_that_window_to_be_fetched_again(tmp_path):
    store = Checkpoints(tmp_path)
    store.keep("contracts/NSE:NIFTY50-INDEX/2026-09-01", {"s": "ok"})
    with (tmp_path / "checkpoints.jsonl").open("a") as log:
        log.write('{"key": "contracts/NSE:NIFTY50-INDEX/2026-09-08", "fi')
    later = Checkpoints(tmp_path)
    assert later.answer("contracts/NSE:NIFTY50-INDEX/2026-09-01") == {"s": "ok"}
    assert later.answer("contracts/NSE:NIFTY50-INDEX/2026-09-08") is None


def test_a_checkpoint_whose_answer_file_is_gone_is_fetched_again(tmp_path):
    store = Checkpoints(tmp_path)
    store.keep("contracts/NSE:NIFTY50-INDEX/2026-09-01", {"s": "ok"})
    (tmp_path / file_for("contracts/NSE:NIFTY50-INDEX/2026-09-01")).unlink()
    assert (
        Checkpoints(tmp_path).answer("contracts/NSE:NIFTY50-INDEX/2026-09-01") is None
    )


@pytest.mark.parametrize(
    "key",
    ["expired/../../etc/2026-09-01", "expired/NSE:NIFTY/../x", "expired//x", "a b/c"],
)
def test_a_key_that_could_leave_the_folder_is_refused(key):
    with pytest.raises(ValueError):
        file_for(key)


def test_errors_are_logged_one_line_each(tmp_path):
    log = ErrorLog(tmp_path / "errors.jsonl")
    log.record(
        "history/NSE:INDIAVIX-INDEX/2026-09-01/2026-11-30", -300, "invalid symbol"
    )
    lines = (tmp_path / "errors.jsonl").read_text().splitlines()
    assert [json.loads(line) for line in lines] == [
        {
            "key": "history/NSE:INDIAVIX-INDEX/2026-09-01/2026-11-30",
            "code": -300,
            "message": "invalid symbol",
        }
    ]
