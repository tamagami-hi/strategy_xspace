from dataclasses import replace
from datetime import date

from ssp_worker.inputs import EventDays, InputRefused, View

DAYS = (
    "select date, kind, underlying from market_events "
    "order by date, kind, underlying nulls first"
)
SPANS = (
    "select first_day, last_day from market_event_spans order by first_day, last_day"
)


def event_rows(connection) -> dict:
    days = connection.execute(DAYS).fetchall()
    spans = connection.execute(SPANS).fetchall()
    return {
        "days": [
            {"date": day.isoformat(), "kind": kind, "underlying": underlying}
            for day, kind, underlying in days
        ],
        "spans": [
            {"first_day": first.isoformat(), "last_day": last.isoformat()}
            for first, last in spans
        ],
    }


def span_of(row: dict) -> tuple[date, date]:
    first = date.fromisoformat(row["first_day"])
    last = date.fromisoformat(row["last_day"])
    if last < first:
        raise ValueError(f"the span {first} to {last} ends before it starts")
    return first, last


def added(kinds: dict, key, kind: str) -> None:
    kinds[key] = tuple(sorted({*kinds.get(key, ()), kind}))


def parsed(listed: dict) -> EventDays:
    kinds: dict[date, tuple[str, ...]] = {}
    own: dict[date, dict[str, tuple[str, ...]]] = {}
    for row in listed["days"]:
        day, kind = date.fromisoformat(row["date"]), row["kind"]
        underlying = row.get("underlying")
        if not isinstance(kind, str):
            raise TypeError(f"the kind {kind!r} is not a word")
        if underlying is None:
            added(kinds, day, kind)
        elif isinstance(underlying, str):
            added(own.setdefault(day, {}), underlying, kind)
        else:
            raise TypeError(f"the underlying {underlying!r} is not a name")
    spans = tuple(span_of(row) for row in listed["spans"])
    return EventDays(kinds, spans, own)


def read_events(listed, view: View) -> View:
    if listed is None:
        return view
    try:
        return replace(view, events=parsed(listed))
    except (KeyError, TypeError, ValueError) as error:
        raise InputRefused(f"job.json's event days: {error}") from None
