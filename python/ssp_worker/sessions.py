from datetime import date, timedelta

from ssp_worker.inputs import InputRefused

CLOSED = "closed"
WEEKEND = 5


def closed_days(market: dict) -> frozenset[date]:
    listed = market.get(CLOSED)
    if not isinstance(listed, list) or not all(isinstance(day, str) for day in listed):
        raise InputRefused("job.json's market lists no days every exchange is closed")
    try:
        return frozenset(date.fromisoformat(day) for day in listed)
    except ValueError as error:
        raise InputRefused(f"job.json's market closed days: {error}") from None


def sessions_between(first: date, last: date, closed: frozenset[date]) -> list[date]:
    found, day = [], first
    while day <= last:
        if day.weekday() < WEEKEND and day not in closed:
            found.append(day)
        day += timedelta(days=1)
    return found
