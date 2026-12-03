"""D62 task 2: the replay study, the fills and the levels of a local ssp-app on 127.0.0.1:31560.

python3 d62-local-replay.py bench <onebook|put> [play seconds]
python3 d62-local-replay.py fills <run fills.parquet> <day>...     (pyarrow)
python3 d62-local-replay.py levels <out prefix> <day>...
"""

import importlib.util
import json
import sys
import threading
import time
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = "http://127.0.0.1:31560"
ADMIN = ("e2e-admin", "the end-to-end admin password")
STRATEGY = {"fill_model": "next_touch", "fill_delay_seconds": 1, "capital_paise": 8_000_000}
SIDE = {-1: "sell", 1: "buy"}


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


driver = load("driver", ROOT / "tools/teststack/driver.py")


def signed_in():
    client = driver.Client(BASE, *ADMIN)
    client.sign_in()
    return client


def opened(client, day):
    row = driver.strategy_named(client, "D62 onebook")
    body = {"date": day, "underlying": "NIFTY",
            "strategy": {"strategy_id": row["id"], "strategy_version": 1, **STRATEGY}}
    got = client.post("/api/v1/replays", body)
    return got["replay_id"], got["grid"]


def events(client, replay):
    request = client._request("GET", f"/api/v1/replays/{replay}/stream", None)
    name, data = None, []
    for raw in urllib.request.urlopen(request, timeout=120):
        line = raw.decode().rstrip("\n")
        if line.startswith("event:"):
            name = line[6:].strip()
        elif line.startswith("data:"):
            data.append(line[5:].lstrip())
        elif line == "" and name:
            yield name, "\n".join(data)
            name, data = None, []


def bench(client, which, play):
    study = load("study", HERE / "d62-replay-study.py")
    study.driver = driver
    study.ONEBOOK = "D62 onebook"
    study.PUT_NAME = "D62 put"
    study.STRATEGY = STRATEGY
    return study.bench(client, ["bench", which, "2026-11-27", play])


def fills(client, path, days):
    import pyarrow.parquet as pq
    run = pq.read_table(path).to_pylist()
    for day in days:
        replay, grid = opened(client, day)
        heard, done = [], threading.Event()

        def listen():
            for name, data in events(client, replay):
                if name == "fill":
                    heard.append(json.loads(data))
                if name == "end":
                    done.set()
                    return

        threading.Thread(target=listen, daemon=True).start()
        time.sleep(1)
        client.post(f"/api/v1/replays/{replay}/control", {"action": "seek", "ts": grid["last_ts"]})
        done.wait(60)
        got = sorted((f["ts"], f["leg"], f["security_id"], f["side"], f["qty"], f["price_paise"],
                      f["reason"], f["decision_ts"]) for f in heard)
        want = sorted((r["ts"], r["leg"], r["security_id"], SIDE[r["side"]], r["quantity"], r["fill_price"],
                       r["reason"], r["decision_ts"]) for r in run if str(r["date"]) == day)
        print(day, "replay", len(got), "run", len(want), "equal", got == want)
        client.delete(f"/api/v1/replays/{replay}")


def levels(client, prefix, days):
    for day in days:
        replay, grid = opened(client, day)
        client.post(f"/api/v1/replays/{replay}/control", {"action": "seek", "ts": grid["last_ts"]})
        time.sleep(1)
        whole = next(data for name, data in events(client, replay) if name == "levels")
        Path(f"{prefix}_{day}.json").write_text(whole)
        client.delete(f"/api/v1/replays/{replay}")


if __name__ == "__main__":
    command, rest = sys.argv[1], sys.argv[2:]
    client = signed_in()
    if command == "bench":
        print(json.dumps(bench(client, rest[0], rest[1] if len(rest) > 1 else "10"), default=str))
    elif command == "fills":
        fills(client, rest[0], rest[1:])
    elif command == "levels":
        levels(client, rest[0], rest[1:])
