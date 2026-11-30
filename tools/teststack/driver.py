"""Drive the test stack's API from inside ssp-test-worker (DEP-10).

Standard library only. ssp_test.sh drive unpacks this file and any --file
beside it into the worker's tmpfs and runs it there with the test admin's
password on stdin, so the password is never an argument and never printed.
Every answer is JSON on stdout; progress goes to stderr.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
import time
import urllib.error
import urllib.request
from email.message import Message
from pathlib import Path
from typing import Any
from urllib.parse import urlencode

BASE = "http://127.0.0.1:47460"
FINISHED = frozenset({"done", "failed", "cancelled"})
BUSY = 429
TAKEN = 409
BUSY_TRIES = 40
BUSY_SECONDS = 1.5
REQUEST_SECONDS = 120
POLL_SECONDS = 5
WAIT_SECONDS = 6 * 3600
PAGE_LIMIT = 500


class DriverError(Exception):
    def __init__(self, method: str, path: str, status: int, answer: Any) -> None:
        super().__init__(f"{method} {path} answered {status}: {answer}")
        self.status = status
        self.answer = answer


def log(text: str) -> None:
    print(text, file=sys.stderr, flush=True)


def session_cookie(headers: Message) -> str:
    for header in headers.get_all("Set-Cookie") or []:
        name, _, rest = header.partition("=")
        if name.strip() == "ssp_session":
            return rest.split(";", 1)[0]
    raise DriverError("POST", "/api/v1/auth/login", 200, "no ssp_session cookie")


def parsed(text: str) -> Any:
    if not text:
        return None
    try:
        return json.loads(text)
    except json.JSONDecodeError:
        return text


class Client:
    def __init__(self, base: str, username: str, password: str) -> None:
        self.base = base.rstrip("/")
        self.username = username
        self._password = password
        self._cookie = None
        self._csrf = None

    def sign_in(self) -> dict:
        credentials = {"username": self.username, "password": self._password}
        answer, headers = self._send("POST", "/api/v1/auth/login", credentials)
        self._cookie = session_cookie(headers)
        self._csrf = answer["csrf_token"]
        return answer["user"]

    def get(self, path: str, **query: Any) -> Any:
        kept = {key: value for key, value in query.items() if value is not None}
        return self._send("GET", f"{path}?{urlencode(kept)}" if kept else path)[0]

    def post(self, path: str, body: Any) -> Any:
        return self._send("POST", path, body)[0]

    def delete(self, path: str) -> Any:
        return self._send("DELETE", path)[0]

    def _request(self, method: str, path: str, body: Any) -> urllib.request.Request:
        headers = {"Accept": "application/json"}
        if body is not None:
            headers["Content-Type"] = "application/json"
        if self._cookie:
            headers["Cookie"] = f"ssp_session={self._cookie}"
        if self._csrf and method != "GET":
            headers["X-SSP-CSRF"] = self._csrf
        data = None if body is None else json.dumps(body).encode()
        return urllib.request.Request(
            self.base + path, data=data, method=method, headers=headers
        )

    def _send(self, method: str, path: str, body: Any = None) -> tuple[Any, Message]:
        for _ in range(BUSY_TRIES):
            request = self._request(method, path, body)
            try:
                with urllib.request.urlopen(request, timeout=REQUEST_SECONDS) as answer:
                    return parsed(answer.read().decode()), answer.headers
            except urllib.error.HTTPError as error:
                if error.code == BUSY:
                    time.sleep(BUSY_SECONDS)
                    continue
                raise DriverError(
                    method, path, error.code, parsed(error.read().decode())
                ) from None
        raise DriverError(method, path, BUSY, f"still busy after {BUSY_TRIES} tries")


def pages(client: Client, path: str, limit: int = PAGE_LIMIT, **query: Any) -> list:
    items, cursor = [], None
    while True:
        page = client.get(path, limit=limit, cursor=cursor, **query)
        items.extend(page.get("items") or [])
        cursor = page.get("next_cursor")
        if not cursor:
            return items


def validate(client: Client, spec: dict) -> dict:
    return client.post("/api/v1/strategies/validate", {"spec": spec})


def strategy_named(client: Client, name: str) -> dict | None:
    found = [
        row
        for row in pages(client, "/api/v1/strategies", limit=100)
        if row["name"] == name
    ]
    return found[0] if found else None


def save_strategy(client: Client, spec: dict) -> dict:
    body = {"name": spec["name"], "description": spec.get("description"), "spec": spec}
    try:
        return client.post("/api/v1/strategies", body)
    except DriverError as error:
        if error.status != TAKEN:
            raise
    existing = strategy_named(client, spec["name"])
    if existing is None:
        raise DriverError("POST", "/api/v1/strategies", TAKEN, "taken, yet not found")
    added = client.post(f"/api/v1/strategies/{existing['id']}/versions", {"spec": spec})
    return {"id": existing["id"], "version": added["version"]}


def run_settings(args: argparse.Namespace) -> dict:
    return {
        "date_from": args.date_from,
        "date_to": args.date_to,
        "data_mode": "per_second",
        "bar_timeframe": None,
        "fill_model": args.fill_model,
        "fill_delay_seconds": args.fill_delay,
        "capital_paise": args.capital_paise,
        "brokerage_plan_id": args.plan,
        "include_untrusted_days": args.untrusted,
        "accepted_warnings": args.accept,
    }


def start_run(client: Client, strategy: dict, name: str, settings: dict) -> dict:
    body = {
        "strategy_id": strategy["id"],
        "strategy_version": strategy["version"],
        "name": name,
        **settings,
    }
    return client.post("/api/v1/runs", body)


def start_sweep(
    client: Client, strategy: dict, name: str, settings: dict, search: dict
) -> dict:
    body = {
        "strategy_id": strategy["id"],
        "strategy_version": strategy["version"],
        "name": name,
        **settings,
        **search,
    }
    return client.post("/api/v1/sweeps", body)


def held_note(view: dict) -> str:
    job = view.get("job") or {}
    starts = job.get("starts_after_ts")
    if not starts:
        return ""
    return " (held until " + time.strftime("%H:%M", time.localtime(starts / 1000)) + ")"


def wait_for(
    client: Client, kind: str, ident: str, timeout: int = WAIT_SECONDS
) -> dict:
    path = f"/api/v1/{'runs' if kind == 'run' else 'sweeps'}/{ident}"
    deadline = time.monotonic() + timeout
    said = None
    while True:
        view = client.get(path)
        done = view.get("days_done", view.get("trials_done"))
        line = f"{kind} {ident}: {view['status']} {done if done is not None else ''}"
        line = line.rstrip() + held_note(view)
        if line != said:
            log(line)
            said = line
        if view["status"] in FINISHED:
            return view
        if time.monotonic() > deadline:
            raise TimeoutError(
                f"{kind} {ident} still {view['status']} after {timeout} s"
            )
        time.sleep(POLL_SECONDS)


def metrics(client: Client, run_id: str) -> dict:
    return client.get(f"/api/v1/runs/{run_id}/metrics")


def trades(client: Client, run_id: str) -> list:
    return pages(client, f"/api/v1/runs/{run_id}/trades")


def trials(client: Client, sweep_id: str) -> list:
    return pages(client, f"/api/v1/sweeps/{sweep_id}/trials", limit=100)


def checked_spec(client: Client, path: str) -> tuple[dict, dict]:
    spec = json.loads(Path(path).read_text())
    checked = validate(client, spec)
    if not checked.get("valid"):
        raise SystemExit(json.dumps({"validation": checked}, indent=2))
    return spec, checked


def command_run(client: Client, args: argparse.Namespace) -> dict:
    spec, checked = checked_spec(client, args.spec)
    strategy = save_strategy(client, spec)
    started = start_run(client, strategy, args.name or spec["name"], run_settings(args))
    answer = {
        "strategy": strategy,
        "warnings": checked.get("warnings"),
        "started": started,
    }
    if args.no_wait:
        return answer
    view = wait_for(client, "run", started["run_id"], args.timeout)
    answer["run"] = {
        key: view.get(key) for key in ("status", "error", "days_done", "days_total")
    }
    if view["status"] == "done":
        answer["metrics"] = metrics(client, started["run_id"])
        answer["trades"] = trades(client, started["run_id"])
    return answer


def command_sweep(client: Client, args: argparse.Namespace) -> dict:
    spec, checked = checked_spec(client, args.spec)
    strategy = save_strategy(client, spec)
    search = {"kind": args.kind, "objective": args.objective}
    if args.samples is not None:
        search["samples"] = args.samples
    if args.seed is not None:
        search["seed"] = args.seed
    name = args.name or f"{spec['name']} sweep"
    started = start_sweep(client, strategy, name, run_settings(args), search)
    answer = {
        "strategy": strategy,
        "warnings": checked.get("warnings"),
        "started": started,
    }
    if args.no_wait:
        return answer
    view = wait_for(client, "sweep", started["sweep_id"], args.timeout)
    answer["sweep"] = {key: view.get(key) for key in ("status", "error", "trials_done")}
    answer["trials"] = trials(client, started["sweep_id"])
    return answer


def command_study(client: Client, args: argparse.Namespace) -> Any:
    location = Path(args.file).resolve()
    spec = importlib.util.spec_from_file_location(location.stem, location)
    module = importlib.util.module_from_spec(spec)
    module.driver = sys.modules[__name__]
    spec.loader.exec_module(module)
    return module.study(client, args.rest)


COMMANDS = {
    "whoami": lambda client, args: {
        "me": {
            k: v for k, v in client.get("/api/v1/auth/me").items() if k != "csrf_token"
        },
        "market": client.get("/api/v1/market/status"),
    },
    "validate": lambda client, args: validate(
        client, json.loads(Path(args.spec).read_text())
    ),
    "run": command_run,
    "sweep": command_sweep,
    "wait": lambda client, args: wait_for(client, args.kind, args.id, args.timeout),
    "metrics": lambda client, args: metrics(client, args.id),
    "trades": lambda client, args: trades(client, args.id),
    "trials": lambda client, args: trials(client, args.id),
    "study": command_study,
}


def add_run_settings(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("spec", help="the strategy document, a JSON file")
    parser.add_argument("--from", dest="date_from", required=True, help="YYYY-MM-DD")
    parser.add_argument("--to", dest="date_to", required=True, help="YYYY-MM-DD")
    parser.add_argument("--name", help="the run's or sweep's name")
    parser.add_argument("--capital-paise", type=int)
    parser.add_argument("--fill-model", default="next_touch")
    parser.add_argument(
        "--fill-delay", type=int, help="whole seconds; unset, the app's"
    )
    parser.add_argument("--plan", type=int, help="a brokerage plan's id")
    parser.add_argument("--untrusted", action="store_true", default=None)
    parser.add_argument("--accept", action="append", default=[], help="a warning code")
    parser.add_argument("--no-wait", action="store_true")
    parser.add_argument("--timeout", type=int, default=WAIT_SECONDS)


def parser_of() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="driver.py", description=__doc__.splitlines()[0]
    )
    parser.add_argument("--base", default=BASE)
    parser.add_argument("--username", required=True)
    parser.add_argument("--password-file", required=True)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("whoami")
    commands.add_parser("validate").add_argument("spec")
    add_run_settings(commands.add_parser("run"))
    sweep = commands.add_parser("sweep")
    add_run_settings(sweep)
    sweep.add_argument("--kind", default="grid", choices=("grid", "random"))
    sweep.add_argument("--objective", default="net_pnl")
    sweep.add_argument("--samples", type=int)
    sweep.add_argument("--seed")
    wait = commands.add_parser("wait")
    wait.add_argument("kind", choices=("run", "sweep"))
    wait.add_argument("id")
    wait.add_argument("--timeout", type=int, default=WAIT_SECONDS)
    for name in ("metrics", "trades", "trials"):
        commands.add_parser(name).add_argument("id")
    study = commands.add_parser("study")
    study.add_argument("file", help="a Python file that defines study(client, args)")
    study.add_argument("rest", nargs=argparse.REMAINDER)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = parser_of().parse_args(argv)
    password = Path(args.password_file).read_text().strip()
    if not password:
        raise SystemExit("the password file is empty")
    client = Client(args.base, args.username, password)
    try:
        client.sign_in()
        answer = COMMANDS[args.command](client, args)
    except DriverError as error:
        print(json.dumps({"error": str(error), "answer": error.answer}, indent=2))
        return 1
    print(json.dumps(answer, indent=2, default=str))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
