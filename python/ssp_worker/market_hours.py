from dataclasses import dataclass
from datetime import date, datetime, time, timedelta, timezone

IST = timezone(timedelta(hours=5, minutes=30))
EXCHANGES = ("NSE", "BSE")
SESSIONS = (
    "select exchange, open, close, effective_from from market_sessions "
    "where segment = 'fo'"
)
SPECIALS = (
    "select exchange, open, close, date, date from special_sessions "
    "where segment = 'fo'"
)
HOLIDAYS = "select date, exchange from exchange_holidays"
HOLD = "select value from settings where key = 'market_hours_hold'"
CLOSED_EVERYWHERE = (
    "select date from exchange_holidays group by date "
    "having count(distinct exchange) = %s order by date"
)


@dataclass(frozen=True)
class Session:
    exchange: str
    open: time
    close: time
    effective_from: date
    on_date: date | None = None


@dataclass(frozen=True)
class Hours:
    date: date
    trading_day: bool
    state: str
    closes: time | None

    @property
    def holds_work(self) -> bool:
        return self.state != "closed"


def is_trading_day(holidays: set, exchange: str, day: date) -> bool:
    return day.isoweekday() < 6 and (day, exchange) not in holidays


def special_on(sessions: list[Session], exchange: str, day: date) -> Session | None:
    rows = (row for row in sessions if row.exchange == exchange and row.on_date == day)
    return next(rows, None)


def in_force(sessions: list[Session], exchange: str, day: date) -> Session | None:
    special = special_on(sessions, exchange, day)
    if special is not None:
        return special
    rows = [row for row in sessions if row.exchange == exchange and row.on_date is None]
    rows = [row for row in rows if row.effective_from <= day]
    return max(rows, key=lambda row: row.effective_from, default=None)


def market_at(instant: datetime, sessions: list[Session], holidays: set) -> Hours:
    local = instant.astimezone(IST)
    day, now = local.date(), local.time()
    trading_day, unknown, closes = False, False, None
    for exchange in EXCHANGES:
        special = special_on(sessions, exchange, day) is not None
        if not special and not is_trading_day(holidays, exchange, day):
            continue
        trading_day = True
        row = in_force(sessions, exchange, day)
        if row is None:
            unknown = True
        elif row.open <= now < row.close:
            closes = row.close if closes is None else max(closes, row.close)
    if unknown:
        return Hours(day, trading_day, "unknown", None)
    return Hours(day, trading_day, "closed" if closes is None else "open", closes)


def sessions_of(connection) -> list[Session]:
    sessions = [Session(*row) for row in connection.execute(SESSIONS).fetchall()]
    return sessions + [Session(*row) for row in connection.execute(SPECIALS).fetchall()]


def current(connection, now: datetime) -> Hours:
    holidays = set(connection.execute(HOLIDAYS).fetchall())
    return market_at(now, sessions_of(connection), holidays)


def listed(row: Session) -> dict:
    return {
        "exchange": row.exchange,
        "open": row.open.isoformat(),
        "close": row.close.isoformat(),
        "effective_from": row.effective_from.isoformat(),
        "on_date": None if row.on_date is None else row.on_date.isoformat(),
    }


def session_rows(connection) -> list[dict]:
    rows = [listed(row) for row in sessions_of(connection)]
    return sorted(
        rows,
        key=lambda row: (row["exchange"], row["on_date"] or "", row["effective_from"]),
    )


def closed_everywhere(connection) -> list[str]:
    rows = connection.execute(CLOSED_EVERYWHERE, (len(EXCHANGES),)).fetchall()
    return [day.isoformat() for (day,) in rows]


def switched_on(connection) -> bool:
    row = connection.execute(HOLD).fetchone()
    return row is not None and row[0] is True


def held(connection, now: datetime) -> bool:
    return switched_on(connection) and current(connection, now).holds_work
