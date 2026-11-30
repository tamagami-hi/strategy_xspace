import json
import sys
import time

DATE_FROM = "2026-09-01"
DATE_TO = "2026-11-27"
CAPITAL_PAISE = 50_000_000
PLAN = 1
K = {"NIFTY": 2, "SENSEX": 1.5}
S = 'straddle("atm")'
CP = "combined_premium"
LENGTHS = (5340, 3300, 2040, 1260, 780, 480)


def ladder_of(series: str) -> str:
    return "first_known(" + ", ".join(f"ema({series}, {n})" for n in LENGTHS) + ")"


def risk(stop: dict | None = None, lock: dict | None = None) -> dict:
    return {
        "stop_loss": stop,
        "target": None,
        "trailing": None,
        "lock_and_trail": lock,
        "daily_limits": None,
        "hybrid_stop_loss": None,
        "check_on": {"type": "ltp"},
    }


STOP_1000 = {"type": "mtm", "value_paise": -100_000}
LOCK = {"lock_at_paise": 100_000, "lock_profit_paise": 50_000, "trail_every_paise": 50_000, "trail_by_paise": 50_000}


def premium(pct: int) -> dict:
    return {"type": "premium_pct", "value": pct}


def straddle_ladder(f: str) -> str:
    return f"{S} crosses_above {f} * {ladder_of(S)}"


def spread_ladder(op: str, f: str) -> str:
    return f"{CP} {op} {f} * {ladder_of(CP)}"


EXITS = [
    ("held", "held to 15:15", None, []),
    ("rupee", "₹1,000 stop, lock ₹500 at ₹1,000, trail ₹500", risk(STOP_1000, LOCK), []),
    ("stop1000", "₹1,000 MTM stop alone", risk(STOP_1000), []),
    ("fib55", "straddle crosses 1.02 x its 55-min EMA", None, [f"{S} crosses_above 1.02 * ema({S}, 3300)"]),
    ("ladder101", "straddle ladder 8-89 min at 1.01", None, [straddle_ladder("1.01")]),
    ("ladder102", "straddle ladder 8-89 min at 1.02", None, [straddle_ladder("1.02")]),
    ("ladder103", "straddle ladder 8-89 min at 1.03", None, [straddle_ladder("1.03")]),
    ("spread_gt105", "spread above 1.05 x its ladder", None, [spread_ladder(">", "1.05")]),
    ("spread_gt110", "spread above 1.10 x its ladder", None, [spread_ladder(">", "1.10")]),
    ("spread_x105", "spread crosses 1.05 x its ladder", None, [spread_ladder("crosses_above", "1.05")]),
    ("ladder102_stop1000", "straddle ladder 1.02 and ₹1,000 stop", risk(STOP_1000), [straddle_ladder("1.02")]),
    ("ladder102_prem50", "straddle ladder 1.02 and 50% premium stop", risk(premium(50)), [straddle_ladder("1.02")]),
    ("prem25", "25% premium stop", risk(premium(25)), []),
    ("prem50", "50% premium stop", risk(premium(50)), []),
    ("prem100", "100% premium stop", risk(premium(100)), []),
]

SIDES = {
    "put": ("PE", "spot < ago(spot, 15m)", "put credit"),
    "call": ("CE", "spot > ago(spot, 15m)", "call credit"),
}


def leg(ident: str, side: str, action: str, selection: str) -> dict:
    return {
        "id": ident,
        "instrument": {"type": "option", "side": side},
        "action": action,
        "lots": 1,
        "strike": {"type": "strike_type", "selection": selection},
        "risk": {"stop_loss": None, "target": None, "trailing": None, "timed_trailing": None,
                 "lock_and_trail": None, "check_on": {"type": "ltp"}},
        "reentry": None,
        "momentum": None,
        "on_stop_loss": {"open_lazy": []},
        "on_target": {"open_lazy": []},
    }


def spec_of(underlying: str, side_key: str, exit_key: str, words: str, overall: dict | None, exits: list) -> dict:
    side, spot_rule, word = SIDES[side_key]
    short = side.lower()
    return {
        "schema_version": 1,
        "name": f"TEST {underlying} {word} · {exit_key}",
        "description": f"Test stack exit matrix 2026-11-30: IV spike (5 min, k {K[underlying]}, 10 sessions) and spot vs 15 min ago; one entry a day, no re-entry, no target. Exit: {words}.",
        "kind": "builder",
        "underlying": {"type": "index", "name": underlying},
        "session": {"start": "09:15:00", "end": "15:30:00"},
        "strategy_type": {"type": "intraday"},
        "capital": {"source": "run"},
        "selection_price": "ltp",
        "on_unresolved_leg": "skip_day",
        "parameters": {"k": {"value": K[underlying]}},
        "timing": {"entry": {"between": ["09:20:00", "15:00:00"]}, "exit_time": "15:15:00", "no_reentry_after": "15:00:00"},
        "filters": {"dte": None, "weekdays": None, "vix": None, "regimes": None, "excluded_dates": None},
        "legs": [leg(f"{short}_short", side, "sell", "ATM"), leg(f"{short}_hedge", side, "buy", "OTM4")],
        "lazy_legs": [],
        "leg_settings": {"square_off": "partial", "trail_to_breakeven": None},
        "overall_risk": overall,
        "overall_reentry": None,
        "entry": {"type": "condition", "expr": f'spike("atm_iv", 5m, 10, 5m).up >= param("k") and {spot_rule}', "max_entries": 1},
        "exit_conditions": [{"expr": e, "exit": "all"} for e in exits],
        "slippage": {"pct_of_premium": None},
    }


SETTINGS = {
    "date_from": DATE_FROM, "date_to": DATE_TO, "data_mode": "per_second", "bar_timeframe": None,
    "fill_model": "next_touch", "fill_delay_seconds": 1, "capital_paise": CAPITAL_PAISE,
    "brokerage_plan_id": PLAN, "include_untrusted_days": False, "accepted_warnings": [],
}


JOBS_A_MINUTE = 30
ROOM_KEPT = 8
MINUTE_MS = 60_000


QUEUED_MAX = 50
QUEUE_KEPT = 6


def wait_for_room(client) -> None:
    while True:
        newest = client.get("/api/v1/jobs", order="newest", limit=50).get("items", [])
        now_ms = time.time() * 1000
        recent = sum(1 for job in newest if now_ms - job["created_ts"] < MINUTE_MS)
        active = client.get("/api/v1/jobs", status="queued,claimed,running", limit=100).get("items", [])
        if recent <= JOBS_A_MINUTE - ROOM_KEPT and len(active) <= QUEUED_MAX - QUEUE_KEPT:
            return
        time.sleep(15)


def test_runs(client) -> list:
    return [row for row in driver.pages(client, "/api/v1/runs") if row["name"].startswith("TEST ")]


def submit(client) -> list:
    started = []
    made = {row["name"] for row in test_runs(client)}
    for underlying in K:
        for side_key in SIDES:
            for exit_key, words, overall, exits in EXITS:
                spec = spec_of(underlying, side_key, exit_key, words, overall, exits)
                if spec["name"] in made:
                    continue
                checked = driver.validate(client, spec)
                if not checked.get("valid"):
                    started.append({"name": spec["name"], "invalid": checked})
                    continue
                wait_for_room(client)
                strategy = driver.save_strategy(client, spec)
                run = driver.start_run(client, strategy, spec["name"], SETTINGS)
                started.append({"book": f"{underlying} {side_key}", "exit": exit_key, "run": run["run_id"]})
                driver.log(f"queued {spec['name']}")
    return started


def summary(client, row: dict) -> dict:
    view = client.get(f"/api/v1/runs/{row['run']}")
    out = {**row, "status": view["status"]}
    if view["status"] != "done":
        return out
    spreads = {}
    for t in driver.trades(client, row["run"]):
        key = f"{t['entry_date']} {t['entry_ts']}"
        s = spreads.setdefault(key, {"net": 0.0, "known": True, "reasons": set()})
        if t.get("net_pnl_nano_paise") is None:
            s["known"] = False
        else:
            s["net"] += int(t["net_pnl_nano_paise"]) / 1e11
        s["reasons"].add(t.get("exit_reason") or "?")
    nets = [s["net"] for s in spreads.values() if s["known"]]
    reasons = {}
    for s in spreads.values():
        for r in s["reasons"]:
            reasons[r] = reasons.get(r, 0) + 1
    m = driver.metrics(client, row["run"])
    m = m.get("metrics", m)
    drawdown = (m.get("max_drawdown") or {}).get("value")
    out.update({
        "trades": len(spreads), "unknown": len(spreads) - len(nets),
        "net": round(sum(nets)) if nets else None, "won": sum(1 for x in nets if x > 0),
        "worst": round(min(nets)) if nets else None, "best": round(max(nets)) if nets else None,
        "max_drawdown": round(int(drawdown) / 100) if drawdown is not None else None, "reasons": reasons,
    })
    return out


def smoke(client) -> list:
    rows = []
    for exit_key, words, overall, exits in EXITS:
        if exit_key not in ("ladder102", "spread_x105"):
            continue
        spec = spec_of("NIFTY", "put", exit_key, words, overall, exits)
        spec["name"] = f"SMOKE {spec['name']}"
        checked = driver.validate(client, spec)
        if not checked.get("valid"):
            rows.append({"exit": exit_key, "invalid": checked})
            continue
        strategy = driver.save_strategy(client, spec)
        settings = {**SETTINGS, "date_from": "2026-11-17", "date_to": "2026-11-27"}
        run = driver.start_run(client, strategy, spec["name"], settings)
        driver.wait_for(client, "run", run["run_id"], 1800)
        rows.append(summary(client, {"book": "NIFTY put", "exit": exit_key, "run": run["run_id"]}))
    return rows


def study(client, args: list) -> list:
    if args[:1] == ["smoke"]:
        return smoke(client)
    if args[:1] == ["submit"]:
        return submit(client)
    if args[:1] == ["collect"]:
        rows = []
        for run in test_runs(client):
            head, _, exit_key = run["name"].partition(" · ")
            _, underlying, side, _ = head.split(" ", 3)
            rows.append(summary(client, {"book": f"{underlying} {side}", "exit": exit_key, "run": run["id"]}))
        return rows
    if args[:1] == ["status"]:
        runs = test_runs(client)
        counts = {}
        for run in runs:
            counts[run["status"]] = counts.get(run["status"], 0) + 1
        return {"runs": len(runs), "by_status": counts}
    raise SystemExit("study exits_study.py submit | collect FILE")
