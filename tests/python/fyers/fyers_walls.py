import json
from collections.abc import Callable
from dataclasses import dataclass
from datetime import date, timedelta
from urllib.parse import parse_qs, urlsplit

from fyers_wide import MASTERS, TODAY, Wide, world
from fyers_world import minutes, weekdays
from tools.fyers.backfill import Backfill
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.ist import day_start
from tools.fyers.ladder import STEPS
from tools.fyers.rawstore import Raw
from tools.fyers.transport import Reply

TOKEN = Token("SPXXXXE7-100", "eyJ.access", None, None)
VIX = "NSE:INDIAVIX-INDEX"
VIX_COVER = "_coverage/index/NSE_INDIAVIX-INDEX.json"
YESTERDAY = TODAY - timedelta(days=1)
SERVER_ERROR = {
    "s": "error",
    "code": -99,
    "message": "Something went wrong. Please contact support",
}
INVALID_INPUT = {"s": "error", "code": -50, "message": "Invalid input"}


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


class Direct:
    def run(self, call):
        return call()


class Counting(Raw):
    def __init__(self, out, codec):
        super().__init__(out, codec)
        self.read = []

    def text(self, key):
        found = super().text(key)
        if found is not None:
            self.read.append(key)
        return found


def spot_windows(count: int, span: int = 100) -> list[tuple[int, int]]:
    found, end = [], YESTERDAY
    for _ in range(count):
        first = end - timedelta(days=span - 1)
        found.append((day_start(first), day_start(end + timedelta(days=1)) - 1))
        end = first - timedelta(days=1)
    return found


def span_of(query: dict) -> tuple[int, int]:
    return int(query["range_from"]), int(query["range_to"])


@dataclass
class Walled:
    wide: Wide
    wall: Callable[[dict], Reply | None]

    @property
    def calls(self) -> list[tuple[str, dict]]:
        return self.wide.calls

    def send(self, method: str, url: str, headers: dict, body: bytes | None) -> Reply:
        parts = urlsplit(url)
        query = {k: v[0] for k, v in parse_qs(parts.query).items()}
        reply = self.wall(query)
        if reply is None:
            return self.wide.send(method, url, headers, body)
        self.wide.calls.append((parts.path, query))
        return reply


def refusal(body: dict) -> Reply:
    return Reply(200 if body["code"] == -99 else 422, json.dumps(body))


def blocks(symbol: str, window: tuple[int, int], body: dict) -> Callable:
    def wall(query: dict) -> Reply | None:
        if query.get("symbol") == symbol and span_of(query) == window:
            return refusal(body)
        return None

    return wall


def minutes_from(symbol: str, day: date, body: dict = INVALID_INPUT) -> Callable:
    def wall(query: dict) -> Reply | None:
        if query.get("symbol") != symbol or query["resolution"] in ("1D", "1M"):
            return None
        return refusal(body) if span_of(query)[0] < day_start(day) else None

    return wall


def vix_world(since: date) -> Wide:
    wide = world()
    wide.refuse.pop(VIX)
    wide.history[(VIX, "1")] = minutes(weekdays(since, YESTERDAY))
    return wide


def run(send, out, steps=STEPS[:1], masters=MASTERS):
    raw = Counting(out, Plain())
    client = FyersClient(send, TOKEN, Direct(), sleep=lambda seconds: None)
    job = Backfill(client, raw, out, masters, lambda line: None)
    return job.run((1,), steps, TODAY), raw


def answers(raw: Counting) -> list[str]:
    return [key for key in raw.read if not key.startswith("lists/")]


def asked(calls: list[tuple[str, dict]], symbol: str, resolution: str = "1"):
    return [
        span_of(q)
        for _, q in calls
        if q.get("symbol") == symbol and q.get("resolution") == resolution
    ]


def cover_file(out, where: str = VIX_COVER) -> dict:
    return json.loads((out / where).read_text())
