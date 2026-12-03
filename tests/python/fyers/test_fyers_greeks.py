import json
from datetime import date, timedelta
from urllib.parse import urlencode

from fyers_wide import GREEK_COLUMNS, MASTERS, TODAY, world
from tools.fyers.backfill import Backfill
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.files import write_json
from tools.fyers.ist import day_start
from tools.fyers.ladder import SAFETY_FLOOR, STEPS, window_start
from tools.fyers.rawstore import Raw, relative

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
    client = FyersClient(wide.send, TOKEN, Direct())
    job = Backfill(client, Raw(out, Plain()), out, MASTERS, lambda line: None)
    return job.run((1,), STEPS[:1], TODAY)


def asked(wide):
    return [q for path, q in wide.calls if path == EXPIRED]


def kept_without_greeks(out, symbols):
    raw, fake = Raw(out, Plain()), world()
    end = day_start(NOVEMBER + timedelta(days=1)) - 1
    start = window_start(STEPS[0], end, SAFETY_FLOOR)
    for symbol in symbols:
        query = {"symbol": symbol, "resolution": "1", "date_format": "0"}
        query |= {"range_from": str(start), "range_to": str(end), "include_oi": "1"}
        text = fake.send(
            "GET", f"https://api-t1.fyers.in{EXPIRED}?{urlencode(query)}", {}, None
        ).text
        key = f"1MIN/expired/NSE:NIFTY50-INDEX/{NOVEMBER}/{symbol}/{start}-{end}"
        candles = json.loads(text)["candles"]
        raw.keep(key, text, "ok", len(candles))
        first = candles[0][0]
        kind = "future" if symbol.endswith("FUT") else "option"
        window = [start, end, len(candles), first, 0]
        cover = {"step": "1MIN", "first": first, "last": candles[-1][0]}
        cover |= {"stopped": "started", "windows": [window]}
        record = {"symbol": symbol, "kind": kind, "endpoint": "expired"}
        where = f"{kind}/NSE:NIFTY50-INDEX/{NOVEMBER}/{symbol}"
        write_json(
            out / "_coverage" / relative(where, ".json"), record | {"steps": [cover]}
        )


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
    from tools.fyers.estimate import greek_re_asks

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
    assert "Greeks: 2 option series kept without Greeks, each asked again once" in shown
    assert "Greek re-asks: ~2 requests" in dry_run(MASTERS, raw, TODAY)
