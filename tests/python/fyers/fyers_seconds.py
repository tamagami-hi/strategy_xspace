import json
from dataclasses import dataclass, field
from datetime import date, datetime, timedelta
from urllib.parse import parse_qs, urlsplit

from fyers_world import reply
from test_fyers_cli import Plain, Run

from tools.fyers.ist import IST, day_start, ist_day
from tools.fyers.masters import BASE
from tools.fyers.rawstore import Raw
from tools.fyers.transport import Reply

TODAY = date(2026, 12, 18)
NOW = datetime(2026, 12, 18, 10, 0, tzinfo=IST)
NIFTY = "NSE:NIFTY50-INDEX"
SENSEX = "BSE:SENSEX-INDEX"
NIFTY_TOKEN = "101000000026000"
SENSEX_TOKEN = "12100000001"
EDGE = date(2026, 12, 7)
HOLIDAY = date(2026, 12, 10)
HISTORY = "/data/history"
EXPIRED = "/data/history/fno/expired/historical-data"
EXPIRY_DATES = "/data/history/fno/expired/expiry-dates"
CONTRACTS = "/data/history/fno/expired/underlying-symbols"
OPEN_SECONDS = 9 * 3600 + 15 * 60
BARS = 3
GREEK_COLUMNS = ["implied_volatility", "delta", "gamma", "theta", "vega"]
INVALID = {"s": "error", "code": -50, "message": "Invalid input"}


def nifty_options(code: str) -> list[str]:
    return [
        f"NSE:NIFTY{code}{strike}{side}" for strike in (26000,) for side in ("CE", "PE")
    ]


def sensex_options(code: str) -> list[str]:
    return [
        f"BSE:SENSEX{code}{strike}{side}"
        for strike in (85000,)
        for side in ("CE", "PE")
    ]


LIVE_NIFTY = {date(2026, 12, 22): nifty_options("26D22"), date(2026, 12, 29): []}
LIVE_NIFTY_FUTURES = {
    date(2026, 12, 29): "NSE:NIFTY26DECFUT",
    date(2027, 1, 26): "NSE:NIFTY27JANFUT",
}
LIVE_SENSEX = {date(2026, 12, 24): sensex_options("26D24")}
LIVE_SENSEX_FUTURES = {date(2027, 1, 28): "BSE:SENSEX27JANFUT"}
NIFTY_DEC_08 = nifty_options("26D08")
NIFTY_DEC_15 = nifty_options("26D15")
SENSEX_DEC_10 = sensex_options("26D10")
SENSEX_DEC_17 = sensex_options("26D17")
SENSEX_DEC_FUT = "BSE:SENSEX26DECFUT"


def weekdays(first: date, last: date, skip: frozenset[date] = frozenset()) -> set[date]:
    span = [first + timedelta(days=n) for n in range((last - first).days + 1)]
    return {d for d in span if d.weekday() < 5 and d not in skip}


def stamps(day: date) -> list[int]:
    return [day_start(day) + OPEN_SECONDS + 5 * n for n in range(BARS)]


@dataclass
class Seconds:
    days: dict[str, set[date]] = field(default_factory=dict)
    edge: date = EDGE
    expiries: dict[str, dict[str, list[str]]] = field(default_factory=dict)
    contracts: dict[tuple[str, str], dict] = field(default_factory=dict)
    refuse_all: dict | None = None
    refuse_greeks: bool = False
    token_dead: bool = False
    calls: list[tuple[str, dict]] = field(default_factory=list)

    def send(self, method: str, url: str, headers: dict, body: bytes | None) -> Reply:
        parts = urlsplit(url)
        if url.startswith(BASE):
            self.calls.append((url, {}))
            name = parts.path.rsplit("/", 1)[1].removesuffix(".csv")
            return Reply(200, masters_text()[name])
        query = {k: v[0] for k, v in parse_qs(parts.query).items()}
        self.calls.append((parts.path, query))
        if self.token_dead:
            return reply({"s": "error", "code": -8, "message": "token expired"}, 401)
        symbol = query.get("symbol", "")
        if parts.path == EXPIRY_DATES:
            first = date.fromisoformat(query["range_from"])
            last = date.fromisoformat(query["range_to"])
            lists = self.expiries.get(symbol, {"options": [], "futures": []})
            inside = {
                k: [d for d in v if first <= date.fromisoformat(d) <= last]
                for k, v in lists.items()
            }
            return reply({"s": "ok", "code": 200, "data": {"expiry_dates": inside}})
        if parts.path == CONTRACTS:
            found = self.contracts.get(
                (symbol, query["expiry_date"]), {"options": [], "futures": []}
            )
            return reply({"s": "ok", "code": 200, "data": {"contracts": found}})
        return self.candles(parts.path, query, symbol)

    def candles(self, path: str, query: dict, symbol: str) -> Reply:
        assert query["resolution"] == "5S"
        if self.refuse_all is not None:
            return reply(self.refuse_all, 400)
        day = ist_day(int(query["range_from"]))
        if day <= self.edge:
            return reply(INVALID, 400)
        expired = path == EXPIRED
        greeks = expired and query.get("include_greeks") == "1"
        if greeks and self.refuse_greeks:
            return reply({**INVALID, "data": {"include_greeks": "not at 5S"}}, 422)
        with_oi = query.get("include_oi") == "1" or query.get("oi_flag") == "1"
        width = 7 if with_oi else 6
        held = day in self.days.get(symbol, set())
        rows = [
            [t, 10.0, 11.0, 9.0, 10.5, 75, 1500][:width] + ([0.2] * 5 if greeks else [])
            for t in (stamps(day) if held else [])
        ]
        answer = {"s": "ok" if rows else "no_data", "candles": rows}
        if expired:
            named = ["timestamp", "open", "high", "low", "close", "volume"]
            answer["columns"] = (
                named
                + ["open_interest"][: width - 6]
                + (GREEK_COLUMNS if greeks else [])
            )
        return Reply(200, json.dumps(answer))

    def asked(self, path: str) -> list[dict]:
        return [query for called, query in self.calls if called == path]


def world() -> Seconds:
    open_days = weekdays(EDGE, TODAY)
    nifty_days = open_days - {HOLIDAY}
    days = {NIFTY: nifty_days, SENSEX: open_days}
    contracts = {
        *NIFTY_DEC_08,
        *NIFTY_DEC_15,
        *LIVE_NIFTY[date(2026, 12, 22)],
        *LIVE_NIFTY_FUTURES.values(),
    }
    days |= {symbol: nifty_days for symbol in contracts}
    sensex = {
        *SENSEX_DEC_10,
        *SENSEX_DEC_17,
        SENSEX_DEC_FUT,
        *LIVE_SENSEX_FUTURES.values(),
    }
    days |= {symbol: open_days for symbol in sensex}
    return Seconds(
        days=days,
        expiries={
            NIFTY: {
                "options": ["2026-11-24", "2026-12-01", "2026-12-08", "2026-12-15"],
                "futures": ["2026-09-29", "2026-10-27", "2026-11-24"],
            },
            SENSEX: {
                "options": ["2026-12-03", "2026-12-10", "2026-12-17"],
                "futures": ["2026-10-29", "2026-11-26", "2026-12-10"],
            },
        },
        contracts={
            (NIFTY, "2026-11-24"): {"options": nifty_options("26N24"), "futures": []},
            (NIFTY, "2026-12-08"): {"options": NIFTY_DEC_08, "futures": []},
            (NIFTY, "2026-12-15"): {"options": NIFTY_DEC_15, "futures": []},
            (SENSEX, "2026-12-10"): {
                "options": SENSEX_DEC_10,
                "futures": [SENSEX_DEC_FUT],
            },
            (SENSEX, "2026-12-17"): {"options": SENSEX_DEC_17, "futures": []},
        },
    )


def master_row(
    token: str, kind: int, expiry: date | None, symbol: str, strike: str, side: str
) -> str:
    epoch = "" if expiry is None else str(day_start(expiry) + 15 * 3600 + 1800)
    under = NIFTY_TOKEN if symbol.startswith("NSE:") else SENSEX_TOKEN
    fields = [token, symbol, str(kind), "75", "0.05", "", "0915-1530|", "2026-12-18"]
    fields += [epoch, symbol, "10", "11", token[-5:], "X", "1", strike, side, under]
    return ",".join([*fields, "", "0", "0"])


def options_rows(listed: dict[date, list[str]], first: int) -> list[str]:
    rows = []
    for expiry, symbols in listed.items():
        for symbol in symbols:
            first += 1
            rows.append(
                master_row(str(first), 14, expiry, symbol, "26000", symbol[-2:])
            )
    return rows


def masters_text() -> dict[str, str]:
    nifty_futures = [
        master_row(str(900 + n), 11, expiry, symbol, "0", "XX")
        for n, (expiry, symbol) in enumerate(LIVE_NIFTY_FUTURES.items())
    ]
    sensex_futures = [
        master_row(str(950 + n), 11, expiry, symbol, "0", "XX")
        for n, (expiry, symbol) in enumerate(LIVE_SENSEX_FUTURES.items())
    ]
    return {
        "NSE_CM": master_row(NIFTY_TOKEN, 10, None, NIFTY, "0", "XX"),
        "BSE_CM": master_row(SENSEX_TOKEN, 10, None, SENSEX, "0", "XX"),
        "NSE_FO": "\n".join(options_rows(LIVE_NIFTY, 100) + nifty_futures),
        "BSE_FO": "\n".join(options_rows(LIVE_SENSEX, 200) + sensex_futures),
    }


def keep_masters(run: Run, day: date = TODAY) -> None:
    raw = Raw(run.out, Plain())
    for name, text in masters_text().items():
        raw.keep_file(f"masters/{day}/{name}", ".csv", text.encode())


def ready(tmp_path, now: datetime = NOW) -> Run:
    run = Run(tmp_path, now=now)
    run.token(issued=now)
    keep_masters(run)
    return run


def seconds(run: Run, fake: Seconds, *extra: str, now: datetime = NOW) -> int:
    run.send = fake.send
    run.now = now
    run.lines.clear()
    return run("seconds", "--workers", "1", *extra)


def history_days(fake: Seconds, symbol: str) -> list[date]:
    return [
        ist_day(int(q["range_from"]))
        for q in fake.asked(HISTORY) + fake.asked(EXPIRED)
        if q["symbol"] == symbol
    ]
