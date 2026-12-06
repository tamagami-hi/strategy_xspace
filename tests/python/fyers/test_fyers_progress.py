import json
import socket
import subprocess
import sys
import time
import urllib.request
from datetime import date, datetime
from pathlib import Path

from fyers_wide import FIXTURES, MASTERS, TODAY, world
from tools.fyers.backfill import Backfill
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.ist import IST, ist_day
from tools.fyers.ladder import STEPS
from tools.fyers.masters import NAMES
from tools.fyers.progress_days import Progress
from tools.fyers.rawstore import Raw

CHECKOUT = Path(__file__).resolve().parents[3]
TOKEN = Token("SPXXXXE7-100", "eyJ.access", None, None)
NOW = datetime(2026, 12, 3, 21, 0, tzinfo=IST)
DAY = date(2026, 11, 27)
HOLIDAY = date(2026, 10, 2)


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


class Direct:
    def run(self, call):
        return call()


def downloaded(out, stages=(1,), refuse_vix=False, refuse_greeks=(), listed=None):
    wide = world()
    wide.refuse_greeks |= set(refuse_greeks)
    for key, extra in (listed or {}).items():
        held = wide.contracts[key]
        wide.contracts[key] = {kind: held[kind] + extra.get(kind, []) for kind in held}
    nifty = ("NSE:NIFTY50-INDEX", "1")
    wide.history[nifty] = [t for t in wide.history[nifty] if ist_day(t) != HOLIDAY]
    if not refuse_vix:
        wide.refuse = {}
        wide.history[("NSE:INDIAVIX-INDEX", "1")] = wide.history[nifty]
    folder = out / "_raw" / "masters" / TODAY.isoformat()
    folder.mkdir(parents=True)
    for name in NAMES:
        (folder / f"{name}.csv").write_text(
            (FIXTURES / f"master_{name}.csv").read_text()
        )
    client = FyersClient(wide.send, TOKEN, Direct())
    job = Backfill(client, Raw(out, Plain()), out, MASTERS, lambda line: None)
    job.run(stages, STEPS[:1], TODAY)
    return out


def snapshot(out):
    return Progress(out, Plain).snapshot(NOW)


def on(snap, scope, day, part="states"):
    first = date.fromisoformat(snap["first_day"])
    return snap["scopes"][scope][part][(day - first).days]


def stage(snap, number):
    return next(s for s in snap["stages"] if s["number"] == number)


def drop_checkpoint(out, fragment):
    log = out / "_state" / "checkpoints.jsonl"
    lines = log.read_text().splitlines()
    kept = [line for line in lines if fragment not in line]
    assert len(kept) == len(lines) - 1
    log.write_text("\n".join(kept) + "\n")


def test_a_day_is_complete_when_every_planned_request_covering_it_is_kept(tmp_path):
    snap = snapshot(downloaded(tmp_path))
    assert snap["plan_day"] == TODAY.isoformat()
    assert on(snap, "1", DAY) == "c"
    assert on(snap, "1", DAY, "done") > 0
    assert on(snap, "1", DAY, "pending") == 0


def test_a_refused_greeks_window_counts_once_by_its_plain_answer(tmp_path):
    answered = snapshot(downloaded(tmp_path / "answered"))
    refusing = ("NSE:NIFTY26D0125000CE",)
    refused = snapshot(downloaded(tmp_path / "refused", refuse_greeks=refusing))
    assert stage(refused, 1)["done"] == stage(answered, 1)["done"]
    assert on(refused, "1", DAY, "done") == on(answered, "1", DAY, "done")
    assert on(refused, "1", DAY) == "c"


def test_one_missing_checkpoint_makes_the_day_partial(tmp_path):
    out = downloaded(tmp_path)
    drop_checkpoint(out, "NSE:NIFTY26D0125100PE/")
    snap = snapshot(out)
    assert on(snap, "1", DAY) == "p"
    assert on(snap, "1", DAY, "pending") == 1


def free_port() -> int:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def listening_hosts(port: int) -> set[str]:
    found = set()
    for table in ("/proc/net/tcp", "/proc/net/tcp6"):
        for row in Path(table).read_text().splitlines()[1:]:
            local, state = row.split()[1], row.split()[3]
            host, hex_port = local.rsplit(":", 1)
            if state == "0A" and int(hex_port, 16) == port:
                found.add(host)
    return found


def tree(root: Path) -> dict[str, tuple[int, int]]:
    return {
        str(p.relative_to(root)): (p.stat().st_size, p.stat().st_mtime_ns)
        for p in [root, *root.rglob("*")]
    }


def small_store(out: Path) -> Path:
    state = out / "_state"
    state.mkdir(parents=True)
    key = "1MIN/history/NSE:NIFTY50-INDEX/1787596200-1796236199"
    entry = {
        "key": key,
        "file": "1MIN/history/NSE_NIFTY50-INDEX/1787596200-1796236199.json.zst",
        "s": "ok",
        "candles": 25212,
    }
    (state / "checkpoints.jsonl").write_text(json.dumps(entry) + "\n")
    cover = out / "_coverage" / "index"
    cover.mkdir(parents=True)
    (cover / "NSE_NIFTY50-INDEX.json").write_text(
        json.dumps({"symbol": "NSE:NIFTY50-INDEX", "kind": "index", "steps": []})
    )
    return out


def serve(out: Path, port: int) -> subprocess.Popen:
    return subprocess.Popen(
        [sys.executable, "-B", "-m", "tools.fyers.progress"]
        + ["--listen", str(port), "--out", str(out)],
        cwd=CHECKOUT,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )


def test_the_server_binds_loopback_writes_nothing_and_exits_when_stdin_closes(
    tmp_path,
):
    out = small_store(tmp_path / "out")
    before = tree(out)
    port = free_port()
    server = serve(out, port)
    try:
        assert server.stdout.readline().startswith(f"Serving http://127.0.0.1:{port}")
        assert listening_hosts(port) == {"0100007F"}
        page = urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=10)
        assert page.headers["Content-Type"].startswith("text/html")
        assert "<title>" in page.read().decode("utf-8")
        data = urllib.request.urlopen(
            f"http://127.0.0.1:{port}/progress.json", timeout=30
        )
        assert stage(json.load(data), 1)["done"] == 1
        server.stdin.close()
        assert server.wait(timeout=10) == 0
    finally:
        server.kill()
    assert tree(out) == before


def next_snapshot(stream) -> dict:
    while True:
        line = stream.readline()
        assert line, "the event stream ended"
        if line.startswith(b"data: "):
            return json.loads(line[len(b"data: ") :])


def test_each_new_read_is_sent_to_an_open_page_as_soon_as_it_ends(tmp_path):
    out = small_store(tmp_path / "out")
    port = free_port()
    server = serve(out, port)
    try:
        assert server.stdout.readline().startswith(f"Serving http://127.0.0.1:{port}")
        stream = urllib.request.urlopen(f"http://127.0.0.1:{port}/events", timeout=30)
        assert stream.headers["Content-Type"] == "text/event-stream"
        assert stage(next_snapshot(stream), 1)["done"] == 1
        earlier = {
            "key": "1MIN/history/NSE:NIFTY50-INDEX/1778956200-1787596199",
            "file": "1MIN/history/NSE_NIFTY50-INDEX/1778956200-1787596199.json.zst",
            "s": "ok",
            "candles": 25000,
        }
        with (out / "_state" / "checkpoints.jsonl").open("a") as log:
            log.write(json.dumps(earlier) + "\n")
        deadline = time.monotonic() + 20
        while stage(next_snapshot(stream), 1)["done"] != 2:
            assert time.monotonic() < deadline, "the new checkpoint was never sent"
        stream.close()
        server.stdin.close()
        assert server.wait(timeout=10) == 0
    finally:
        server.kill()


def test_an_unlisted_expiry_is_estimated_from_the_fetched_lists_mean(tmp_path):
    out = downloaded(tmp_path)
    drop_checkpoint(out, "lists/contracts/NSE:NIFTY50-INDEX/2026-12-01")
    first = stage(snapshot(out), 1)
    assert first["expiries"] == 2
    assert first["lists"] == 1
    kept = len((out / "_state" / "checkpoints.jsonl").read_text().splitlines())
    assert first["planned"] == kept + 1 + 3


def test_a_contract_listed_twice_for_one_expiry_counts_once(tmp_path):
    nifty = ("NSE:NIFTY50-INDEX", "2026-12-01")
    twice = {nifty: {"options": ["NSE:NIFTY26D0125000CE"]}}
    snap = snapshot(downloaded(tmp_path, listed=twice))
    assert stage(snap, 1)["planned"] == stage(snap, 1)["done"]
    assert on(snap, "1", DAY) == "c"


def test_a_contract_listed_under_two_expiries_counts_under_both(tmp_path):
    both = {("NSE:NIFTY50-INDEX", "2026-12-01"): {"futures": ["NSE:NIFTY26NOVFUT"]}}
    snap = snapshot(downloaded(tmp_path, listed=both))
    assert stage(snap, 1)["planned"] == stage(snap, 1)["done"]
    assert on(snap, "1", date(2026, 11, 20)) == "c"
