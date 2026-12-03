"""D62: the replay's engine time, CPU and levels stream on the test stack (ssp_test.sh drive ... study)."""

import json
import threading
import time
import urllib.request

ONEBOOK = ("ONEBOOK Spike NIFTY put credit, then its call credit after a losing exit · each side its own book, "
           "ladder on the put, 50% premium stop, exit 15:10")
PUT_NAME = "REPLAYSPEED put alone · spike entry, Fibonacci ladder 1.02, 50% premium stop, exit 15:10"
STRATEGY = {"fill_model": "next_touch", "fill_delay_seconds": 1, "capital_paise": 8_000_000,
            "brokerage_plan_id": 1}


def put_spec(onebook):
    spec = json.loads(json.dumps(onebook))
    side = spec["entry"]["sides"][0]
    spec["legs"] = spec["legs"][:2]
    spec["entry"] = {"type": "condition", "expr": side["expr"], "max_entries": 1}
    spec["exit_conditions"] = side["exit_conditions"]
    spec["name"] = PUT_NAME
    return spec


def ids(client):
    one = driver.strategy_named(client, ONEBOOK)
    full = client.get(f"/api/v1/strategies/{one['id']}")
    version = full.get("latest_version") or full.get("version")
    spec = full.get("spec") or (full.get("latest") or {}).get("spec")
    if spec is None:
        got = client.get(f"/api/v1/strategies/{one['id']}/versions/{version}")
        spec = got.get("spec")
    put = driver.strategy_named(client, PUT_NAME)
    if put is None:
        saved = driver.save_strategy(client, put_spec(spec))
        put = {"id": saved["id"], "version": saved["version"]}
    else:
        put_full = client.get(f"/api/v1/strategies/{put['id']}")
        put = {"id": put["id"], "version": put_full.get("latest_version") or put_full.get("version")}
    return {"onebook": {"id": one["id"], "version": version}, "put": put}


class Stream(threading.Thread):
    def __init__(self, client, replay):
        super().__init__(daemon=True)
        self.request = client._request("GET", f"/api/v1/replays/{replay}/stream", None)
        self.events = []
        self.stop = False

    def run(self):
        with urllib.request.urlopen(self.request, timeout=600) as answer:
            name, data = None, []
            for raw in answer:
                if self.stop:
                    return
                line = raw.decode().rstrip("\n")
                if line.startswith("event:"):
                    name = line[6:].strip()
                elif line.startswith("data:"):
                    data.append(line[5:].lstrip())
                elif line == "":
                    if name is not None:
                        self.events.append((time.time(), name, "\n".join(data)))
                    name, data = None, []


def levels_shape(text):
    got = json.loads(text)
    lines = got.get("lines") or {}
    changes = got.get("changes") or {}
    defs = got.get("defs") or []
    roles = {}
    for d in defs:
        roles[d["role"]] = roles.get(d["role"], 0) + 1
    return {"bytes": len(text), "seconds": len(got.get("after") or []) + (1 if got.get("from_ts") else 0),
            "lines": len(lines), "changes": len(changes), "defs": len(defs), "roles": roles,
            "change_points": sum(len(v) for v in changes.values()), "steps": len(got.get("steps") or []),
            "from_start": got.get("from_start")}


def summary(events, since, until):
    picked = [e for e in events if since <= e[0] <= until]
    by = {}
    for _, name, data in picked:
        row = by.setdefault(name, {"count": 0, "bytes": 0, "max_bytes": 0})
        row["count"] += 1
        row["bytes"] += len(data)
        row["max_bytes"] = max(row["max_bytes"], len(data))
    return by


def control(client, replay, body):
    started = time.time()
    got = client.post(f"/api/v1/replays/{replay}/control", body)
    return time.time() - started, got


def bench(client, args):
    which, date = args[1], args[2]
    play_for = float(args[3]) if len(args) > 3 else 30.0
    known = ids(client)[which]
    marks = {}
    marks["open_start"] = time.time()
    opened = client.post("/api/v1/replays", {"date": date, "underlying": "NIFTY", "strategy": {
        "strategy_id": known["id"], "strategy_version": known["version"], **STRATEGY}})
    marks["open_end"] = time.time()
    replay = opened["replay_id"]
    grid = opened["grid"]
    stream = Stream(client, replay)
    stream.start()
    time.sleep(2)
    out = {"strategy": which, "version": known["version"], "date": date, "replay": replay,
           "seconds": grid["seconds"], "open_s": marks["open_end"] - marks["open_start"]}
    steps = []
    marks["step_start"] = time.time()
    for _ in range(3):
        took, state = control(client, replay, {"action": "step", "seconds": 3600})
        steps.append({"s": took, "ts": state["state"]["ts"] if "state" in state else state.get("ts")})
    marks["step_end"] = time.time()
    out["step_3600"] = steps
    time.sleep(1)
    marks["seek_start"] = time.time()
    took, _ = control(client, replay, {"action": "seek", "ts": grid["last_ts"]})
    marks["seek_end"] = time.time()
    out["seek_to_end_s"] = took
    time.sleep(2)
    took, _ = control(client, replay, {"action": "seek", "ts": grid["first_ts"] + 20700 * 1000})
    out["seek_back_to_1500_s"] = took
    time.sleep(2)
    took, _ = control(client, replay, {"action": "seek", "ts": grid["first_ts"]})
    out["seek_to_start_s"] = took
    time.sleep(2)
    marks["whole_start"] = time.time()
    took, _ = control(client, replay, {"action": "seek", "ts": grid["last_ts"]})
    marks["whole_end"] = time.time()
    out["seek_whole_day_s"] = took
    time.sleep(2)
    took, _ = control(client, replay, {"action": "seek", "ts": grid["first_ts"]})
    time.sleep(2)
    control(client, replay, {"action": "speed", "speed": 60})
    marks["play_start"] = time.time()
    control(client, replay, {"action": "play"})
    time.sleep(play_for)
    took, state = control(client, replay, {"action": "pause"})
    marks["play_end"] = time.time()
    state = state.get("state", state)
    out["play"] = {"wall_s": marks["play_end"] - marks["play_start"],
                   "replayed_s": (state["ts"] - grid["first_ts"]) / 1000}
    time.sleep(1)
    stream.stop = True
    levels = [(at, data) for at, name, data in stream.events if name == "levels"]
    out["levels_first"] = levels_shape(levels[0][1]) if levels else None
    after_seek = [d for at, d in levels if marks["seek_start"] <= at <= marks["seek_end"] + 2]
    out["levels_after_seek_end"] = levels_shape(after_seek[-1]) if after_seek else None
    in_play = [levels_shape(d) for at, d in levels if marks["play_start"] <= at <= marks["play_end"]]
    out["levels_in_play"] = {"sends": len(in_play),
                             "mean_bytes": sum(x["bytes"] for x in in_play) / max(1, len(in_play)),
                             "max_bytes": max((x["bytes"] for x in in_play), default=0),
                             "mean_seconds": sum(x["seconds"] for x in in_play) / max(1, len(in_play))}
    out["events_in_play"] = summary(stream.events, marks["play_start"], marks["play_end"])
    out["events_step"] = summary(stream.events, marks["step_start"], marks["step_end"] + 1)
    out["marks"] = marks
    client.delete(f"/api/v1/replays/{replay}")
    return out


def study(client, args):
    if args and args[0] == "ids":
        return ids(client)
    if args and args[0] == "bench":
        return bench(client, args)
    if args and args[0] == "fills":
        return fills(client, args)
    raise SystemExit("study replay_speed.py ids | bench <onebook|put> <date> [play seconds]")


RUN = "ONEBOOK 2026-09-01 to 2026-12-02"


def fills(client, args):
    runs = {r["name"]: r for r in driver.pages(client, "/api/v1/runs")}
    row = runs[RUN]
    got = driver.pages(client, f"/api/v1/runs/{row['id']}/fills")
    keep = ("ts", "leg", "security_id", "side", "quantity", "fill_price_paise", "decision_ts", "reason", "fill_id")
    return {"run": row["id"], "status": row["status"], "count": len(got),
            "keys": sorted(got[0].keys()) if got else [],
            "fills": [{k: f.get(k) for k in keep} for f in got]}
