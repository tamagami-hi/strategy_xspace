from datetime import date, time, timedelta

from ssp_worker.inputs import InputRefused
from ssp_worker.market_hours import Session

CLOSED = "closed"
HOURS = "sessions"
WEEKEND = 5


def closed_days(market: dict) -> frozenset[date]:
    listed = market.get(CLOSED)
    if not isinstance(listed, list) or not all(isinstance(day, str) for day in listed):
        raise InputRefused("job.json's market lists no days every exchange is closed")
    try:
        return frozenset(date.fromisoformat(day) for day in listed)
    except ValueError as error:
        raise InputRefused(f"job.json's market closed days: {error}") from None


def session_of(row: dict) -> Session:
    on_date = row["on_date"]
    return Session(
        row["exchange"],
        time.fromisoformat(row["open"]),
        time.fromisoformat(row["close"]),
        date.fromisoformat(row["effective_from"]),
        None if on_date is None else date.fromisoformat(on_date),
    )


def session_hours(market: dict) -> tuple[Session, ...] | None:
    listed = market.get(HOURS)
    if listed is None:
        return None
    if not isinstance(listed, list):
        raise InputRefused("job.json's market session hours are not a list")
    try:
        return tuple(session_of(row) for row in listed)
    except (KeyError, TypeError, ValueError) as error:
        raise InputRefused(f"job.json's market session hours: {error}") from None


def sessions_before(day: date, count: int, closed: frozenset[date]) -> list[date]:
    found, earlier = [], day - timedelta(days=1)
    while len(found) < count:
        if earlier.weekday() < WEEKEND and earlier not in closed:
            found.append(earlier)
        earlier -= timedelta(days=1)
    return found[::-1]


def sessions_between(first: date, last: date, closed: frozenset[date]) -> list[date]:
    found, day = [], first
    while day <= last:
        if day.weekday() < WEEKEND and day not in closed:
            found.append(day)
        day += timedelta(days=1)
    return found
