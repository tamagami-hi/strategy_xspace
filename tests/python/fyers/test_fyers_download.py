import json
from datetime import date

import pytest
from tools.fyers.answers import TokenRejected
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.download import Job, Span, open_download
from tools.fyers.planner import NIFTY
from world_nifty import GAPPY, HOLIDAY, nifty_world

TOKEN = Token("SPXXXXE7-100", "eyJ.access", None, None)
JOB = Job((Span(NIFTY, date(2026, 9, 1), date(2026, 9, 4)),), 2, date(2026, 12, 3))
EXPIRED = "/data/history/fno/expired/historical-data"


class Direct:
    def run(self, call):
        return call()


def download(world, out):
    client = FyersClient(world.send, TOKEN, Direct())
    return open_download(out, client, lambda line: None).run(JOB)


def lines(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def test_a_run_fetches_the_spot_expiries_chain_and_future(tmp_path):
    world = nifty_world()
    summary = download(world, tmp_path)
    paths = [path for path, _ in world.calls]
    assert paths.count("/data/history") == 2
    assert paths.count("/data/history/fno/expired/expiry-dates") == 1
    assert paths.count("/data/history/fno/expired/underlying-symbols") == 3
    assert paths.count(EXPIRED) == 21
    assert (summary.fetched, summary.reused, summary.failed) == (26, 0, 1)


def test_the_strikes_follow_the_spot_close_before_each_expirys_days(tmp_path):
    world = nifty_world()
    download(world, tmp_path)
    asked = {query["symbol"] for path, query in world.calls if path == EXPIRED}
    expected = {
        f"NSE:NIFTY{code}{strike}{side}"
        for code in ("26901", "26908")
        for strike in (24900, 24950, 25000, 25050, 25100)
        for side in ("CE", "PE")
    }
    assert asked == expected | {"NSE:NIFTY26SEPFUT"}


def test_each_option_is_asked_over_the_days_it_was_the_nearest_expiry(tmp_path):
    world = nifty_world()
    download(world, tmp_path)
    windows = {
        query["symbol"]: (query["range_from"], query["range_to"])
        for path, query in world.calls
        if path == EXPIRED
    }
    assert windows["NSE:NIFTY2690125000CE"] == ("1788201000", "1788287399")
    assert windows[GAPPY] == ("1788201000", "1788546599")


def test_every_missing_minute_is_logged_and_none_is_filled(tmp_path):
    download(nifty_world(), tmp_path)
    gaps = {entry["key"]: entry for entry in lines(tmp_path / "gaps.jsonl")}
    spot = gaps["spot/NSE:NIFTY50-INDEX/2026-08-18/2026-09-04"]
    assert spot["missing"] == {"2026-09-02": ["10:00"]}
    assert spot["days_without_candles"] == [HOLIDAY.isoformat()]
    option = gaps[f"expired/{GAPPY}/2026-09-01/2026-09-04"]
    assert option["missing"] == {"2026-09-03": ["11:00"]}
    assert option["missing_minutes"] == 1
    kept = json.loads(
        (
            tmp_path / "raw/expired/NSE_NIFTY2690825000CE/2026-09-01/2026-09-04.json"
        ).read_text()
    )
    assert len(kept["candles"]) == 4 * 375 - 1


def test_india_vix_refused_is_logged_and_the_run_goes_on(tmp_path):
    download(nifty_world(), tmp_path)
    (error,) = lines(tmp_path / "errors.jsonl")
    assert error["key"] == "vix/NSE:INDIAVIX-INDEX/2026-09-01/2026-09-04"
    assert error["code"] == -300


def test_a_second_run_resumes_and_asks_only_what_failed(tmp_path):
    download(nifty_world(), tmp_path)
    again = nifty_world()
    summary = download(again, tmp_path)
    assert [query["symbol"] for _, query in again.calls] == ["NSE:INDIAVIX-INDEX"]
    assert (summary.fetched, summary.reused, summary.failed) == (0, 26, 1)


def test_a_rejected_token_stops_the_run_and_keeps_what_was_fetched(tmp_path):
    world = nifty_world()
    world.token_dies_after = 5
    with pytest.raises(TokenRejected):
        download(world, tmp_path)
    resumed = nifty_world()
    download(resumed, tmp_path)
    assert len(resumed.calls) == 26 + 1 - 4


def test_an_expiry_without_a_spot_close_before_it_is_not_guessed(tmp_path):
    world = nifty_world()
    world.spot = {"NSE:NIFTY50-INDEX": {}}
    download(world, tmp_path)
    asked = [query["symbol"] for path, query in world.calls if path == EXPIRED]
    assert asked == ["NSE:NIFTY26SEPFUT"]
    unplanned = [e for e in lines(tmp_path / "gaps.jsonl") if "unplanned" in e]
    assert {e["expiry"] for e in unplanned} == {"2026-09-01", "2026-09-08"}


def test_a_malformed_answer_is_refused_logged_and_asked_again_later(tmp_path):
    world = nifty_world()
    world.verbatim[GAPPY] = {"s": "ok", "candles": [["09:15", 1, 1, 1, 1, 0]]}
    download(world, tmp_path)
    errors = {e["key"]: e for e in lines(tmp_path / "errors.jsonl")}
    assert (
        "malformed candle"
        in errors[f"expired/{GAPPY}/2026-09-01/2026-09-04"]["message"]
    )
    again = nifty_world()
    download(again, tmp_path)
    asked = [query["symbol"] for _, query in again.calls]
    assert asked == ["NSE:INDIAVIX-INDEX", GAPPY]
