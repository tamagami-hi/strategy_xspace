import json
import shutil
from datetime import date, timedelta

import pytest
from fyers_wide import CLOUDFLARE_1010, GREEK_COLUMNS, MASTERS, TODAY, world
from fyers_world import minutes, weekdays
from tools.fyers.answers import RateLimited, TokenRejected, candle_times
from tools.fyers.backfill import Backfill
from tools.fyers.client import FyersClient
from tools.fyers.coverage import coverage_record
from tools.fyers.credentials import Token
from tools.fyers.estimate import greek_re_asks
from tools.fyers.files import write_json
from tools.fyers.ist import day_start
from tools.fyers.ladder import STEPS, climb
from tools.fyers.rawstore import Raw, relative
from tools.fyers.transport import Reply

TOKEN = Token("SPXXXXE7-100", "eyJ.access", None, None)
EXPIRED = "/data/history/fno/expired/historical-data"
NOVEMBER = date(2026, 11, 24)
OLD = ["NSE:NIFTY26N2425000CE", "NSE:NIFTY26N2425000PE", "NSE:NIFTY26NOVFUT"]


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


class Direct:
    def run(self, call):
        return call()


def backfill(wide, out):
    client = FyersClient(wide.send, TOKEN, Direct(), sleep=lambda seconds: None)
    job = Backfill(client, Raw(out, Plain()), out, MASTERS, lambda line: None)
    return job.run((1,), STEPS[:1], TODAY)


def asked(wide):
    return [q for path, q in wide.calls if path == EXPIRED]


def kept_without_greeks(out, symbols, wide=None):
    raw = Raw(out, Plain())
    client = FyersClient((wide or world()).send, TOKEN, Direct())
    place = f"NSE:NIFTY50-INDEX/{NOVEMBER}"
    for symbol in symbols:

        def fetch(step, start, end, symbol=symbol):
            got = client.expired_history(symbol, step.resolution, start, end)
            times = candle_times(got.body)
            key = f"{step.name}/expired/{place}/{symbol}/{start}-{end}"
            raw.keep(key, got.text, got.body["s"], len(times))
            return times

        kind = "future" if symbol.endswith("FUT") else "option"
        covers = climb(STEPS[:1], day_start(NOVEMBER + timedelta(days=1)), fetch, True)
        record = coverage_record(symbol, kind, "expired", covers, [])
        write_json(
            out / "_coverage" / relative(f"{kind}/{place}/{symbol}", ".json"), record
        )


def refusing(*symbols):
    wide = world()
    wide.refuse_greeks |= set(symbols)
    return wide


def long_lived():
    wide = world()
    life = weekdays(NOVEMBER - timedelta(days=130), NOVEMBER)
    wide.expired[(OLD[0], "1")] = minutes(life)
    return wide


def test_every_expired_option_request_asks_for_greeks_and_keeps_them_by_name(tmp_path):
    wide = world()
    backfill(wide, tmp_path)
    options = [q for q in asked(wide) if not q["symbol"].endswith("FUT")]
    futures = [q for q in asked(wide) if q["symbol"].endswith("FUT")]
    assert options and all(q.get("include_greeks") == "1" for q in options)
    assert futures and all("include_greeks" not in q for q in futures)
    raw = Raw(tmp_path, Plain())
    greek_keys = [
        e["key"] for e in raw.entries() if e["key"].startswith("1MIN/expired-greeks/")
    ]
    assert len(greek_keys) == len(options)
    body = json.loads(raw.text(greek_keys[0]))
    assert body["columns"][-5:] == GREEK_COLUMNS
    assert body["candles"][0][-5:] == [17.84, 0.5127, 0.0006, -38.52, 4.21]
    errors = (tmp_path / "_state/errors.jsonl").read_text()
    assert "-50" not in errors and "include_greeks" not in errors


def test_a_contract_kept_without_greeks_is_asked_again_once_after_the_new_work(
    tmp_path,
):
    kept_without_greeks(tmp_path, OLD)
    wide = world()
    backfill(wide, tmp_path)
    symbols = [q["symbol"] for q in asked(wide)]
    assert symbols.count(OLD[0]) == 1 and symbols.count(OLD[1]) == 1
    assert OLD[2] not in symbols
    every = [q.get("symbol") for _, q in wide.calls]
    first = min(every.index(s) for s in OLD[:2])
    assert set(every[first:]) == set(OLD[:2])
    assert any(path.endswith("/data/history") for path, _ in wide.calls[:first])
    again = world()
    backfill(again, tmp_path)
    assert asked(again) == []


def test_status_and_the_dry_run_count_the_greek_re_asks(tmp_path):
    kept_without_greeks(tmp_path, OLD)
    assert greek_re_asks(Raw(tmp_path, Plain())) == 2
    backfill(world(), tmp_path)
    assert greek_re_asks(Raw(tmp_path, Plain())) == 0


def test_the_status_and_dry_run_lines_name_the_greek_re_asks(tmp_path):
    from datetime import datetime

    from tools.fyers.estimate import dry_run
    from tools.fyers.ist import IST
    from tools.fyers.report import status

    kept_without_greeks(tmp_path, OLD)
    raw = Raw(tmp_path, Plain())
    now = datetime(2026, 12, 3, 21, 0, tzinfo=IST)
    shown = status(None, tmp_path, raw, now, tmp_path / "checkout")
    assert (
        "Greeks: 2 option series kept without Greeks, 2 windows asked again with them"
        in shown
    )
    assert "Greek re-asks: ~2 requests" in dry_run(MASTERS, raw, TODAY)


def test_a_refused_greeks_window_is_asked_plain_once_and_kept(tmp_path):
    symbol = "NSE:NIFTY26D0125000CE"
    wide = refusing(symbol)
    backfill(wide, tmp_path)
    mine = [q.get("include_greeks") for q in asked(wide) if q["symbol"] == symbol]
    assert mine == ["1", None]
    kept = [e for e in Raw(tmp_path, Plain()).entries() if f"/{symbol}/" in e["key"]]
    plain = [e for e in kept if e["key"].startswith("1MIN/expired/")]
    refused = [e for e in kept if e["key"].startswith("1MIN/expired-greeks/")]
    assert len(plain) == 1 and plain[0]["candles"] > 0
    assert [e["s"] for e in refused] == ["refused"]
    shutil.rmtree(tmp_path / "_coverage")
    again = refusing(symbol)
    backfill(again, tmp_path)
    assert [q for q in asked(again) if q["symbol"] == symbol] == []


def test_a_kept_plain_option_whose_greeks_are_refused_is_not_asked_again(tmp_path):
    kept_without_greeks(tmp_path, OLD[:1])
    wide = refusing(OLD[0])
    backfill(wide, tmp_path)
    mine = [q.get("include_greeks") for q in asked(wide) if q["symbol"] == OLD[0]]
    assert mine == ["1"]
    again = refusing(OLD[0])
    backfill(again, tmp_path)
    assert [q for q in asked(again) if q["symbol"] == OLD[0]] == []


def test_the_dry_run_counts_the_requests_the_re_asks_make(tmp_path):
    kept_without_greeks(tmp_path, OLD, long_lived())
    counted = greek_re_asks(Raw(tmp_path, Plain()))
    wide = long_lived()
    backfill(wide, tmp_path)
    made = [q for q in asked(wide) if q["symbol"] in OLD[:2]]
    assert counted == len(made) == 3


def test_a_server_error_on_greeks_is_asked_again_and_never_kept_as_refused(tmp_path):
    symbol = "NSE:NIFTY26D0125000CE"
    wide = world()
    wide.greeks_replies[symbol] = Reply(502, json.dumps({"s": "error", "code": 500}))
    backfill(wide, tmp_path)
    kept = [e for e in Raw(tmp_path, Plain()).entries() if f"/{symbol}/" in e["key"]]
    assert kept == []
    again = world()
    backfill(again, tmp_path)
    mine = [q.get("include_greeks") for q in asked(again) if q["symbol"] == symbol]
    assert mine == ["1"]


NEW = "NSE:NIFTY26D0125000CE"


def kept_of(out, symbol):
    return [e for e in Raw(out, Plain()).entries() if f"/{symbol}/" in e["key"]]


def test_a_cloudflare_block_on_greeks_is_never_kept_and_asked_again_with_greeks(
    tmp_path,
):
    wide = world()
    wide.greeks_replies[NEW] = CLOUDFLARE_1010
    backfill(wide, tmp_path)
    assert kept_of(tmp_path, NEW) == []
    again = world()
    backfill(again, tmp_path)
    mine = [q.get("include_greeks") for q in asked(again) if q["symbol"] == NEW]
    assert mine == ["1"]
    assert {e["s"] for e in kept_of(tmp_path, NEW)} == {"ok"}


def test_a_fyers_json_400_with_minus_50_is_still_refused(tmp_path):
    wide = world()
    refusal = {"s": "error", "code": -50, "message": "Invalid input"}
    wide.greeks_replies[NEW] = Reply(400, json.dumps(refusal))
    backfill(wide, tmp_path)
    states = {e["key"].split("/")[1]: e["s"] for e in kept_of(tmp_path, NEW)}
    assert states == {"expired-greeks": "refused", "expired": "ok"}


@pytest.mark.parametrize(
    ("stopped", "stops"),
    [
        (Reply(401, "<html>Unauthorized</html>"), TokenRejected),
        (Reply(429, "Too Many Requests"), RateLimited),
    ],
)
def test_a_token_or_rate_limit_answer_to_greeks_is_never_kept(tmp_path, stopped, stops):
    wide = world()
    wide.greeks_replies[NEW] = stopped
    with pytest.raises(stops):
        backfill(wide, tmp_path)
    assert kept_of(tmp_path, NEW) == []


def test_a_cloudflare_block_on_a_plain_ask_is_asked_again_on_the_next_run(tmp_path):
    future = "NSE:NIFTY26NOVFUT"
    wide = world()
    wide.blocked[future] = CLOUDFLARE_1010
    backfill(wide, tmp_path)
    assert kept_of(tmp_path, future) == []
    again = world()
    backfill(again, tmp_path)
    assert future in [q["symbol"] for q in asked(again)]
    assert {e["s"] for e in kept_of(tmp_path, future)} == {"ok"}


def test_a_minus_99_to_greeks_is_never_kept_and_asked_again_with_greeks(tmp_path):
    wide = world()
    support = {"s": "error", "code": -99, "message": "Something went wrong."}
    wide.greeks_replies[NEW] = Reply(400, json.dumps(support))
    backfill(wide, tmp_path)
    assert kept_of(tmp_path, NEW) == []
    again = world()
    backfill(again, tmp_path)
    mine = [q.get("include_greeks") for q in asked(again) if q["symbol"] == NEW]
    assert mine == ["1"]
    assert {e["s"] for e in kept_of(tmp_path, NEW)} == {"ok"}
