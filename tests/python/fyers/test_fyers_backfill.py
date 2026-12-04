import json

from fyers_wide import GAPPY, MASTERS, NIFTY_GAP, SBIN_GAP, SBIN_HOLE, TODAY, world
from tools.fyers.backfill import Backfill
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw

TOKEN = Token("SPXXXXE7-100", "eyJ.access", None, None)
EXPIRED = "/data/history/fno/expired/historical-data"


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


class Direct:
    def run(self, call):
        return call()


def backfill(wide, out, stages=(1,), steps=STEPS[:1]):
    client = FyersClient(wide.send, TOKEN, Direct())
    job = Backfill(client, Raw(out, Plain()), out, MASTERS, lambda line: None)
    return job.run(stages, steps, TODAY)


def lines(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def asked(wide, path):
    return [query["symbol"] for p, query in wide.calls if p == path]


def test_the_first_stage_asks_every_listed_contract_newest_expiry_first(tmp_path):
    wide = world()
    backfill(wide, tmp_path)
    expired = asked(wide, EXPIRED)
    assert expired[:4] == [
        "NSE:NIFTY26D0125000CE",
        "NSE:NIFTY26D0125000PE",
        "NSE:NIFTY26D0125100CE",
        "NSE:NIFTY26D0125100PE",
    ]
    assert expired[4:] == [
        "NSE:NIFTY26NOVFUT",
        "NSE:NIFTY26N2425000CE",
        "NSE:NIFTY26N2425000PE",
    ]
    active = [
        q for p, q in wide.calls if p == "/data/history" and q.get("oi_flag") == "1"
    ]
    assert [q["symbol"] for q in active] == [
        "NSE:NIFTY2612925000CE",
        "NSE:NIFTY2612925000PE",
        "NSE:NIFTY26DECFUT",
        "BSE:SENSEX2612482000CE",
    ]


def test_answers_are_kept_raw_with_coverage_per_instrument(tmp_path):
    wide = world()
    backfill(wide, tmp_path)
    nifty = json.loads(
        (tmp_path / "_coverage/index/NSE_NIFTY50-INDEX.json").read_text()
    )
    assert nifty["steps"][0]["step"] == "1MIN"
    assert nifty["steps"][0]["stopped"] == "empty"
    contracts = list((tmp_path / "_raw/1MIN").glob("expired*/*/*/*"))
    assert len(contracts) == 7
    assert {p.parent.name for p in contracts} == {"2026-11-24", "2026-12-01"}
    assert {p.parent.parent.name for p in contracts} == {"NSE_NIFTY50-INDEX"}
    option = (
        tmp_path
        / "_coverage/option/NSE_NIFTY50-INDEX/2026-12-01/NSE_NIFTY26D0125000CE.json"
    )
    assert json.loads(option.read_text())["steps"][0]["stopped"] == "started"


def test_a_restart_resumes_from_the_checkpoints_without_asking_fyers_again(tmp_path):
    first = world()
    backfill(first, tmp_path)
    again = world()
    resumed = backfill(again, tmp_path)
    assert [q["symbol"] for _, q in again.calls] == ["NSE:INDIAVIX-INDEX"]
    assert resumed.fetched == 0
    kept = Raw(tmp_path, Plain()).entries()
    assert resumed.reused == len([e for e in kept if e["key"].startswith("lists/")])
    records = list((tmp_path / "_coverage").rglob("*.json"))
    assert resumed.covered + resumed.failed == len(records)


def test_a_gap_inside_covered_time_is_logged_and_never_filled(tmp_path):
    wide = world()
    backfill(wide, tmp_path, stages=(1, 3))
    gaps = {entry["key"]: entry for entry in lines(tmp_path / "_state/gaps.jsonl")}
    assert gaps["1MIN/NSE:NIFTY50-INDEX"]["missing"] == {"2026-10-14": ["10:00"]}
    sbin = gaps["1MIN/NSE:SBIN-EQ"]
    assert sbin["missing"] == {"2026-10-15": ["11:00"]}
    assert sbin["missing_days"] == [SBIN_HOLE.isoformat()]
    assert gaps[f"1MIN/{GAPPY}"]["missing"] == {"2026-11-26": 1}
    texts = [
        p.read_text() for p in (tmp_path / "_raw/1MIN/history/NSE_SBIN-EQ").iterdir()
    ]
    assert not any(str(SBIN_GAP) in text for text in texts)
    assert NIFTY_GAP not in {
        r[0]
        for p in (tmp_path / "_raw/1MIN/history/NSE_NIFTY50-INDEX").iterdir()
        for r in json.loads(p.read_text())["candles"]
    }


def test_india_vix_refused_is_logged_and_asked_again_on_the_next_run(tmp_path):
    backfill(world(), tmp_path)
    (error,) = lines(tmp_path / "_state/errors.jsonl")
    assert error["code"] == -300 and "INDIAVIX" in error["key"]


def test_coarser_steps_are_asked_only_before_each_instruments_one_minute_start(
    tmp_path,
):
    wide = world()
    backfill(wide, tmp_path, stages=(1, 2, 3))
    later = world()
    backfill(later, tmp_path, stages=(1, 2, 3), steps=STEPS)
    starts = {s: min(t) for (s, r), t in later.history.items() if r == "1"}
    coarse = [
        q for p, q in later.calls if p == "/data/history" and q["resolution"] != "1"
    ]
    assert coarse
    assert all(int(q["range_to"]) < starts[q["symbol"]] for q in coarse)
    assert not [q for p, q in later.calls if p == EXPIRED and q["resolution"] != "1"]


def test_extending_down_the_ladder_does_not_log_the_one_minute_gaps_again(tmp_path):
    backfill(world(), tmp_path, stages=(1,))
    before = lines(tmp_path / "_state/gaps.jsonl")
    backfill(world(), tmp_path, stages=(1,), steps=STEPS)
    after = lines(tmp_path / "_state/gaps.jsonl")
    one_minute = [e for e in after if e["step"] == "1MIN"]
    assert one_minute == [e for e in before if e["step"] == "1MIN"]
    assert len(after) >= len(before)


def parallel(wide, out, workers, limiter=None):
    client = FyersClient(wide.send, TOKEN, limiter or Direct())
    job = Backfill(
        client, Raw(out, Plain()), out, MASTERS, lambda line: None, workers=workers
    )
    return job.run((1, 2, 3, 4), STEPS[:1], TODAY)


def kept(root):
    files = {
        str(p.relative_to(root)): p.read_bytes()
        for p in sorted(root.rglob("*"))
        if p.is_file() and "_state" not in p.parts
    }
    states = {
        name: sorted((root / "_state" / name).read_text().splitlines())
        for name in ("checkpoints.jsonl", "gaps.jsonl", "errors.jsonl")
        if (root / "_state" / name).exists()
    }
    return files, states


def test_several_workers_keep_the_same_files_as_one(tmp_path):
    one, many = world(), world()
    alone = parallel(one, tmp_path / "one", 1)
    pooled = parallel(many, tmp_path / "many", 4)
    assert pooled == alone
    assert kept(tmp_path / "many") == kept(tmp_path / "one")
    assert sorted(map(repr, many.calls)) == sorted(map(repr, one.calls))


class Stops(Exception):
    pass


class StopsAfter:
    def __init__(self, calls):
        self.left = calls
        self.after = 0

    def run(self, call):
        if self.left == 0:
            self.after += 1
            raise Stops("token expired")
        self.left -= 1
        return call()


def test_a_fatal_answer_in_one_worker_stops_the_others_starting_new_work(tmp_path):
    import pytest

    stopping = StopsAfter(3)
    with pytest.raises(Stops):
        parallel(world(), tmp_path, 4, stopping)
    assert stopping.after <= 4


def test_a_master_symbol_that_cannot_be_kept_is_logged_and_never_asked(tmp_path):
    from fyers_wide import FIXTURES
    from tools.fyers.masters import parse

    bad = "NSE:NIFTY26DEC 25100CE"
    row = (FIXTURES / "master_NSE_FO.csv").read_text().splitlines()[0]
    extra = row.replace("NSE:NIFTY2612925000CE", bad).replace(
        "101126120935000", "101126120935099"
    )
    masters = {
        **MASTERS,
        "NSE_FO": parse((FIXTURES / "master_NSE_FO.csv").read_text() + extra + "\n"),
    }
    wide = world()
    client = FyersClient(wide.send, TOKEN, Direct())
    Backfill(client, Raw(tmp_path, Plain()), tmp_path, masters, lambda line: None).run(
        (1,), STEPS[:1], TODAY
    )
    assert bad not in {query.get("symbol") for _, query in wide.calls}
    logged = [e for e in lines(tmp_path / "_state/errors.jsonl") if bad in e["message"]]
    assert len(logged) == 1


def test_a_contract_listed_twice_in_an_expiry_is_asked_once(tmp_path, monkeypatch):
    listed = Backfill.contract_list
    monkeypatch.setattr(
        Backfill, "contract_list", lambda self, u, e: listed(self, u, e) * 2
    )
    wide = world()
    parallel(wide, tmp_path, 4)
    expired = asked(wide, EXPIRED)
    assert expired
    assert len(expired) == len(set(expired))


def test_a_contract_held_in_retries_does_not_hold_the_next_expirys_contracts(
    tmp_path,
):
    import threading
    from urllib.parse import parse_qs, urlsplit

    wide = world()
    older_asked = threading.Event()
    waited = []

    def send(method, url, headers, body):
        symbol = parse_qs(urlsplit(url).query).get("symbol", [""])[0]
        if symbol.startswith("NSE:NIFTY26N24") or symbol == "NSE:NIFTY26NOVFUT":
            older_asked.set()
        if symbol == "NSE:NIFTY26D0125000CE" and not waited:
            waited.append(older_asked.wait(timeout=5))
        return wide.send(method, url, headers, body)

    client = FyersClient(send, TOKEN, Direct())
    job = Backfill(
        client, Raw(tmp_path, Plain()), tmp_path, MASTERS, lambda line: None, workers=2
    )
    job.run((1,), STEPS[:1], TODAY)
    assert waited == [True]


def test_a_window_whose_server_error_lasted_is_asked_once_on_the_next_run(tmp_path):
    from tools.fyers.transport import Reply

    wide = world()
    wide.blocked["NSE:NIFTY26NOVFUT"] = Reply(
        200,
        json.dumps(
            {
                "s": "error",
                "code": -99,
                "message": "Something went wrong. Please contact support",
            }
        ),
    )

    def run():
        slept = []
        wide.calls.clear()
        client = FyersClient(wide.send, TOKEN, Direct(), sleep=slept.append)
        job = Backfill(client, Raw(tmp_path, Plain()), tmp_path, MASTERS, print)
        job.run((1,), STEPS[:1], TODAY)
        asks = sum(1 for _, q in wide.calls if q.get("symbol") == "NSE:NIFTY26NOVFUT")
        return slept, asks

    assert run() == ([30, 60, 120], 4)
    assert run() == ([], 1)
    errors = lines(tmp_path / "_state" / "errors.jsonl")
    assert [e["code"] for e in errors if "NIFTY26NOVFUT" in e["key"]] == [-99, -99]
