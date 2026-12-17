import json
from dataclasses import dataclass, field
from datetime import date, timedelta
from urllib.parse import parse_qs, urlsplit

from fyers_world import FIXTURES, at, minutes, reply, weekdays
from tools.fyers.masters import parse
from tools.fyers.transport import Reply

TODAY = date(2026, 12, 3)
MASTERS = {
    name: parse((FIXTURES / f"master_{name}.csv").read_text())
    for name in ("NSE_CM", "BSE_CM", "NSE_FO", "BSE_FO")
}
SPOT_DAYS = weekdays(date(2026, 9, 1), date(2026, 12, 2))
NIFTY_GAP = at(date(2026, 10, 14), 10, 0)
SBIN_GAP = at(date(2026, 10, 15), 11, 0)
SBIN_HOLE = date(2026, 11, 5)
GAPPY = "NSE:NIFTY26D0125100CE"
GREEK_COLUMNS = ["implied_volatility", "delta", "gamma", "theta", "vega"]
GREEK_VALUES = [17.84, 0.5127, 0.0006, -38.52, 4.21]
GREEKLESS = [None, None, None, None, None]
EXPIRED_COLUMNS = [
    "timestamp",
    "open",
    "high",
    "low",
    "close",
    "volume",
    "open_interest",
]


def chain(code: str, strikes=(25000, 25100)) -> list[str]:
    return [f"NSE:NIFTY{code}{s}{side}" for s in strikes for side in ("CE", "PE")]


@dataclass
class Wide:
    history: dict[tuple[str, str], list[int]] = field(default_factory=dict)
    expired: dict[tuple[str, str], list[int]] = field(default_factory=dict)
    expiries: dict[str, dict[str, list[str]]] = field(default_factory=dict)
    contracts: dict[tuple[str, str], dict] = field(default_factory=dict)
    refuse: dict[str, dict] = field(default_factory=dict)
    greekless: set[int] = field(default_factory=set)
    null_greeks: set[str] = field(default_factory=set)
    refuse_greeks: set[str] = field(default_factory=set)
    greeks_replies: dict[str, Reply] = field(default_factory=dict)
    blocked: dict[str, Reply] = field(default_factory=dict)
    calls: list[tuple[str, dict]] = field(default_factory=list)

    def send(self, method: str, url: str, headers: dict, body: bytes | None) -> Reply:
        parts = urlsplit(url)
        query = {k: v[0] for k, v in parse_qs(parts.query).items()}
        self.calls.append((parts.path, query))
        symbol = query.get("symbol", "")
        if symbol in self.blocked:
            return self.blocked[symbol]
        if symbol in self.refuse:
            return reply(self.refuse[symbol], 400)
        if parts.path.endswith("expiry-dates"):
            lists = self.expiries.get(symbol, {"options": [], "futures": []})
            first, last = (
                date.fromisoformat(query["range_from"]),
                date.fromisoformat(query["range_to"]),
            )
            inside = {
                k: [d for d in v if first <= date.fromisoformat(d) <= last]
                for k, v in lists.items()
            }
            return reply(
                {
                    "code": 200,
                    "data": {"expiry_dates": inside},
                    "message": "",
                    "s": "ok",
                }
            )
        if parts.path.endswith("underlying-symbols"):
            found = self.contracts.get(
                (symbol, query["expiry_date"]), {"options": [], "futures": []}
            )
            return reply(
                {"code": 200, "data": {"contracts": found}, "message": "", "s": "ok"}
            )
        expired = parts.path.endswith("historical-data")
        held = self.expired if expired else self.history
        first, last = int(query["range_from"]), int(query["range_to"])
        resolution = query["resolution"]
        times = [t for t in held.get((symbol, resolution), []) if first <= t <= last]
        with_oi = query.get("include_oi") == "1" or query.get("oi_flag") == "1"
        greeks = expired and query.get("include_greeks") == "1"
        if greeks and symbol in self.greeks_replies:
            return self.greeks_replies[symbol]
        if greeks and (symbol.endswith("FUT") or symbol in self.refuse_greeks):
            refused = {"include_greeks": "include_greeks is only for CE and PE"}
            return reply(
                {
                    "code": -50,
                    "data": refused,
                    "message": "Invalid input",
                    "s": "error",
                },
                422,
            )
        width = 7 if with_oi else 6
        rows = [[t, 10.0, 11.0, 9.0, 10.5, 75, 1500][:width] for t in times]
        if greeks:
            rows = [
                row + (GREEKLESS if self.null(symbol, row[0]) else GREEK_VALUES)
                for row in rows
            ]
        body = {"s": "ok" if rows else "no_data", "candles": rows}
        if expired:
            body["columns"] = EXPIRED_COLUMNS[:width] + (
                GREEK_COLUMNS if greeks else []
            )
            if greeks:
                body["greeks_at"] = "candle_close"
        return Reply(200, json.dumps(body))

    def null(self, symbol: str, stamp: int) -> bool:
        return stamp in self.greekless or symbol in self.null_greeks


def world() -> Wide:
    every = minutes(SPOT_DAYS)
    sbin_days = [d for d in SPOT_DAYS if d != SBIN_HOLE]
    wide = Wide(
        history={
            ("NSE:NIFTY50-INDEX", "1"): [t for t in every if t != NIFTY_GAP],
            ("BSE:SENSEX-INDEX", "1"): every,
            ("NSE:NIFTYBANK-INDEX", "1"): every,
            ("NSE:SBIN-EQ", "1"): [t for t in minutes(sbin_days) if t != SBIN_GAP],
            ("NSE:RELIANCE-EQ", "1"): every,
        },
        expiries={
            "NSE:NIFTY50-INDEX": {
                "options": ["2026-11-24", "2026-12-01"],
                "futures": ["2026-11-24"],
            },
        },
        contracts={
            ("NSE:NIFTY50-INDEX", "2026-12-01"): {
                "options": chain("26D01"),
                "futures": [],
            },
            ("NSE:NIFTY50-INDEX", "2026-11-24"): {
                "options": chain("26N24", (25000,)),
                "futures": ["NSE:NIFTY26NOVFUT"],
            },
        },
        refuse={
            "NSE:INDIAVIX-INDEX": {
                "s": "error",
                "code": -300,
                "message": "invalid symbol",
            }
        },
    )
    for expiry, symbols in (
        (date(2026, 12, 1), chain("26D01")),
        (date(2026, 11, 24), chain("26N24", (25000,)) + ["NSE:NIFTY26NOVFUT"]),
    ):
        life = minutes(weekdays(expiry - timedelta(days=20), expiry))
        wide.expired.update({(s, "1"): life for s in symbols})
    wide.expired[(GAPPY, "1")] = [
        t for t in wide.expired[(GAPPY, "1")] if t != at(date(2026, 11, 26), 12, 0)
    ]
    listed = minutes(weekdays(date(2026, 11, 10), date(2026, 12, 2)))
    for symbol in (
        "NSE:NIFTY2612925000CE",
        "NSE:NIFTY2612925000PE",
        "NSE:NIFTY26DECFUT",
    ):
        wide.history[(symbol, "1")] = listed
    return wide


CLOUDFLARE_1010 = Reply(
    403,
    "<!DOCTYPE html><html><head><title>Access denied | api-t1.fyers.in used "
    "Cloudflare to restrict access</title></head><body>Error code 1010</body></html>",
)
