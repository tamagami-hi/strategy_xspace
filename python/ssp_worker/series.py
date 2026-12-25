from bisect import bisect_left
from dataclasses import dataclass
from datetime import date

import numpy as np

from ssp_worker.inputs import View
from ssp_worker.sessions import sessions_before, sessions_between

GAPS = ("no_data", "axis_untrusted")
LEGS = "legs"
POSITIONS = "positions"
NANO_PER_PAISA = 1e9
PPB = 1e9
NO_RATE_DEDUCTED = "Sharpe of P&L: no risk-free rate deducted"
PAISE_PER_RUPEE = 100.0
NEEDS_MARKET = "market table"
WARM_UP_SESSIONS = 120
VIX_SCALE = 100.0


@dataclass(frozen=True)
class Days:
    dates: tuple[date, ...]
    net: np.ndarray
    gross: np.ndarray
    traded: np.ndarray
    dte: np.ndarray
    labels: tuple[dict, ...]

    @property
    def known(self) -> bool:
        return not np.isnan(self.net).any()


@dataclass(frozen=True)
class Trades:
    dates: tuple[date, ...]
    net: np.ndarray
    mae: np.ndarray
    mfe: np.ndarray
    holding_seconds: np.ndarray
    dte: np.ndarray
    entry_ts: np.ndarray
    leg: np.ndarray
    counted: str = LEGS

    @property
    def known(self) -> bool:
        return not np.isnan(self.net).any()


@dataclass(frozen=True)
class Excess:
    values: np.ndarray
    deducted: bool


@dataclass(frozen=True)
class Market:
    name: str
    dates: tuple[date, ...]
    spot_open: np.ndarray
    spot_close: np.ndarray
    vix_open: np.ndarray
    vix_close: np.ndarray
    realised_var: np.ndarray
    iv_open: np.ndarray
    iv_close: np.ndarray
    first_day: date | None = None

    def reported(self, dates) -> np.ndarray:
        shown = [self.first_day is not None and day >= self.first_day for day in dates]
        return np.asarray(shown, dtype=bool)

    @property
    def warm_up(self) -> int:
        return int((~self.reported(self.dates)).sum())


def floats(values, scale: float = 1.0) -> np.ndarray:
    known = [np.nan if value is None else float(value) / scale for value in values]
    return np.asarray(known, dtype=np.float64)


def net_series(view: View) -> list[int | None]:
    daily = view.daily
    days = sorted(
        zip(
            daily.column("date").to_pylist(),
            daily.column("status").to_pylist(),
            daily.column("kept").to_pylist(),
            daily.column("net_pnl").to_pylist(),
        )
    )
    return [net for _, status, kept, net in days if kept and status not in GAPS]


def sessions_of(view: View) -> list[date]:
    days = view.daily.select(["date", "status"]).to_pylist()
    return sorted(day["date"] for day in days if day["status"] not in GAPS)


def counted_on(sessions: list[date], day: date) -> date | None:
    place = bisect_left(sessions, day)
    return sessions[place] if place < len(sessions) else None


def days_of(view: View) -> Days:
    return days_from(view.daily, view.session_dte)


def session_days(rows: list[dict], session: dict | None) -> np.ndarray:
    if session is None:
        return floats(row["dte_nearest"] for row in rows)
    return floats(session["days"].get(row["date"].isoformat()) for row in rows)


def days_from(daily, session: dict | None = None) -> Days:
    rows = sorted(daily.to_pylist(), key=lambda row: row["date"])
    rows = [row for row in rows if row["status"] not in GAPS]

    def booked(name: str) -> np.ndarray:
        return floats(row[name] if row["kept"] else 0 for row in rows)

    return Days(
        dates=tuple(row["date"] for row in rows),
        net=booked("net_pnl"),
        gross=booked("gross_pnl"),
        traded=np.array(
            [row["kept"] and row["status"] == "traded" for row in rows], dtype=bool
        ),
        dte=session_days(rows, session),
        labels=tuple(dict(row["regime_labels"] or ()) for row in rows),
    )


def session_trades(view: View) -> dict | None:
    if view.session_dte is None:
        return None
    found = view.session_dte["trades"]
    rows = sorted(view.trades.to_pylist(), key=lambda row: row["trade_id"])
    by_entry: dict = {}
    for row in rows:
        by_entry.setdefault(row["entry_ts"], found.get(str(row["trade_id"])))
    return {"trades": found, "entries": by_entry}


def trades_of(view: View) -> Trades:
    if view.positions is None:
        return legs_of(view)
    rows = sorted(
        view.positions.to_pylist(), key=lambda row: (row["entry_ts"], row["position"])
    )

    def column(name: str) -> np.ndarray:
        return floats(row[name] for row in rows)

    session = session_trades(view)
    dte = (
        column("dte")
        if session is None
        else floats(session["entries"].get(row["entry_ts"]) for row in rows)
    )
    return Trades(
        dates=tuple(row["entry_date"] for row in rows),
        net=floats((row["net_pnl"] for row in rows), NANO_PER_PAISA),
        mae=column("mae"),
        mfe=column("mfe"),
        holding_seconds=column("holding_seconds"),
        dte=dte,
        entry_ts=column("entry_ts"),
        leg=floats(None for _ in rows),
        counted=POSITIONS,
    )


def legs_of(view: View) -> Trades:
    rows = sorted(
        view.trades.to_pylist(), key=lambda row: (row["entry_ts"], row["trade_id"])
    )

    def column(name: str) -> np.ndarray:
        return floats(row[name] for row in rows)

    session = session_trades(view)
    dte = (
        column("dte")
        if session is None
        else floats(session["trades"].get(str(row["trade_id"])) for row in rows)
    )
    return Trades(
        dates=tuple(row["entry_date"] for row in rows),
        net=floats((row["net_pnl"] for row in rows), NANO_PER_PAISA),
        mae=column("mae"),
        mfe=column("mfe"),
        holding_seconds=column("holding_seconds"),
        dte=dte,
        entry_ts=column("entry_ts"),
        leg=column("leg"),
    )


def rupees(value: float | None) -> float | None:
    return None if value is None else value / PAISE_PER_RUPEE


def with_counted(items: dict, counted: str) -> dict:
    return {
        key: found | {"params": found["params"] | {"counted": counted}}
        for key, found in items.items()
    }


def rates_in_force(dates, rows: list[dict]) -> np.ndarray | None:
    ordered = sorted(
        (date.fromisoformat(row["effective_from"]), row["rate_ppb"] / PPB)
        for row in rows
    )
    rates = []
    for day in dates:
        in_force = [rate for start, rate in ordered if start <= day]
        if not in_force:
            return None
        rates.append(in_force[-1])
    return np.asarray(rates, dtype=np.float64)


def excess_returns(days: Days, record: dict) -> Excess | None:
    capital = record["capital_paise"]
    sessions = record["sessions_per_year"]
    if capital is None or sessions is None:
        return None
    returns = days.net / capital
    rates = rates_in_force(days.dates, record["risk_free_rates"])
    if rates is None:
        return Excess(returns, False)
    return Excess(returns - rates / sessions, True)


def market_dates(view: View, held: dict) -> list:
    days = view.daily.column("date").to_pylist()
    if not days:
        return []
    first, last = min(days), max(days)
    start = warm_up_start(first, held, view.closed)
    kept = {day for day in held if start <= day <= last}
    if view.closed is not None:
        kept |= set(sessions_between(start, last, view.closed))
    return sorted(kept)


def warm_up_start(first: date, held: dict, closed: frozenset | None) -> date:
    earlier = sorted(day for day in held if day < first)
    if not earlier:
        return first
    if closed is None:
        return earlier[-WARM_UP_SESSIONS:][0]
    return max(sessions_before(first, WARM_UP_SESSIONS, closed)[0], earlier[0])


def market_of(view: View) -> Market | None:
    if view.market is None:
        return None
    held = {row["date"]: row for row in view.market.to_pylist()}
    dates = market_dates(view, held)

    def column(name: str, scale: float = 1.0) -> np.ndarray:
        return floats((held.get(day, {}).get(name) for day in dates), scale)

    return Market(
        name=view.underlying,
        dates=tuple(dates),
        spot_open=column("spot_open", PAISE_PER_RUPEE),
        spot_close=column("spot_close", PAISE_PER_RUPEE),
        vix_open=column("vix_open", VIX_SCALE),
        vix_close=column("vix_close", VIX_SCALE),
        realised_var=column("realised_var_1s"),
        iv_open=column("atm_iv_open"),
        iv_close=column("atm_iv_close"),
        first_day=min(view.daily.column("date").to_pylist(), default=None),
    )


def with_warm_up(items: dict, market: Market) -> dict:
    return {
        key: found | {"params": found["params"] | {"warm_up_sessions": market.warm_up}}
        for key, found in items.items()
    }
