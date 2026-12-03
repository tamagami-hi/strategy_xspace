import json
from dataclasses import dataclass, field
from datetime import date, datetime, timedelta
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

from tools.fyers.ist import IST, session_minutes
from tools.fyers.transport import Reply

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures" / "fyers"
EXPIRED_COLUMNS = [
    "timestamp",
    "open",
    "high",
    "low",
    "close",
    "volume",
    "open_interest",
]


def fixture(name: str) -> dict:
    return json.loads((FIXTURES / name).read_text())


def reply(body: dict, status: int = 200) -> Reply:
    return Reply(status, json.dumps(body))


def weekdays(
    first: date, last: date, holidays: frozenset[date] = frozenset()
) -> list[date]:
    span = (last - first).days + 1
    every = [first + timedelta(days=n) for n in range(span)]
    return [day for day in every if day.weekday() < 5 and day not in holidays]


def minutes(days: list[date], skip: frozenset[int] = frozenset()) -> list[int]:
    return [m for day in days for m in session_minutes(day) if m not in skip]


def at(day: date, hour: int, minute: int) -> int:
    return int(
        datetime(day.year, day.month, day.day, hour, minute, tzinfo=IST).timestamp()
    )


@dataclass
class World:
    spot: dict[str, dict[int, float]] = field(default_factory=dict)
    options: dict[str, list[str]] = field(default_factory=dict)
    futures: dict[str, list[str]] = field(default_factory=dict)
    contracts: dict[tuple[str, str], dict] = field(default_factory=dict)
    candles: dict[str, list[int]] = field(default_factory=dict)
    refuse: dict[str, dict] = field(default_factory=dict)
    verbatim: dict[str, dict] = field(default_factory=dict)
    token_dies_after: int | None = None
    calls: list[tuple[str, dict]] = field(default_factory=list)

    def send(self, method: str, url: str, headers: dict, body: bytes | None) -> Reply:
        parts = urlsplit(url)
        query = {name: values[0] for name, values in parse_qs(parts.query).items()}
        self.calls.append((parts.path, query))
        if (
            self.token_dies_after is not None
            and len(self.calls) > self.token_dies_after
        ):
            return reply({"s": "error", "code": -8, "message": "token expired"}, 401)
        symbol = query.get("symbol", "")
        if symbol in self.refuse:
            return reply(self.refuse[symbol], 400)
        if symbol in self.verbatim:
            return reply(self.verbatim[symbol])
        route = {
            "/data/history": self.history,
            "/data/history/fno/expired/expiry-dates": self.expiry_dates,
            "/data/history/fno/expired/underlying-symbols": self.underlying,
            "/data/history/fno/expired/historical-data": self.expired,
        }[parts.path]
        return route(query)

    def window(self, query: dict) -> tuple[int, int]:
        return int(query["range_from"]), int(query["range_to"])

    def history(self, query: dict) -> Reply:
        first, last = self.window(query)
        series = self.spot.get(query["symbol"], {})
        rows = [
            [t, close, close, close, close, 0]
            for t, close in sorted(series.items())
            if first <= t <= last
        ]
        if not rows:
            return reply({"s": "no_data", "candles": []})
        return reply({"s": "ok", "candles": rows})

    def expiry_dates(self, query: dict) -> Reply:
        first = date.fromisoformat(query["range_from"])
        last = date.fromisoformat(query["range_to"])
        symbol = query["symbol"]

        def inside(values: list[str]) -> list[str]:
            return [v for v in values if first <= date.fromisoformat(v) <= last]

        data = {
            "symbol": symbol.split(":")[1],
            "from_date": query["range_from"],
            "to_date": query["range_to"],
            "expiry_dates": {
                "futures": inside(self.futures.get(symbol, [])),
                "options": inside(self.options.get(symbol, [])),
            },
        }
        return reply({"code": 200, "data": data, "message": "", "s": "ok"})

    def underlying(self, query: dict) -> Reply:
        key = (query["symbol"], query["expiry_date"])
        data = {
            "symbol": query["symbol"].split(":")[1],
            "expiry_date": query["expiry_date"],
            "contracts": self.contracts.get(key, {"futures": [], "options": []}),
        }
        return reply({"code": 200, "data": data, "message": "", "s": "ok"})

    def expired(self, query: dict) -> Reply:
        first, last = self.window(query)
        times = [t for t in self.candles.get(query["symbol"], []) if first <= t <= last]
        columns = (
            EXPIRED_COLUMNS if query.get("include_oi") == "1" else EXPIRED_COLUMNS[:6]
        )
        rows = [[t, 10.0, 11.0, 9.0, 10.5, 75, 1500][: len(columns)] for t in times]
        body = {
            "s": "ok" if rows else "no_data",
            "schema_version": 1,
            "symbol": query["symbol"],
            "resolution": query["resolution"],
            "columns": columns,
            "candles": rows,
        }
        return reply(body)
