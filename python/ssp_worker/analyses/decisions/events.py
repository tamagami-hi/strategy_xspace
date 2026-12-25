import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions.drawn import drawn, mean_bars
from ssp_worker.analyses.decisions.held import Book, Held, book_of
from ssp_worker.analyses.decisions.stats import grouped, table
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.split_half import split_day

NAME = "events"
EVENT_DAY = f"{NAME}.event_day"
KIND = f"{NAME}.kind"
KINDS = ("budget", "policy", "election", "results", "other")
DAYS = ("event", "none")
METHODS = {
    EVENT_DAY: (
        "positions by whether the admin's event calendar lists an event on their "
        "entry day for every underlying or for their own; a day no event lists "
        "reads as none only inside a span the calendar lists in full"
    ),
    KIND: (
        "positions by each kind of event the admin's calendar lists on their entry "
        "day for every underlying or for their own; a position on a day of two "
        "kinds counts in each"
    ),
}
BREAKDOWNS = {EVENT_DAY: "event_day", KIND: "kind"}
TITLES = {
    EVENT_DAY: ("The average trade on event days and other days", "entry day"),
    KIND: ("The average trade by the kind of event on its day", "event"),
}
NO_CALENDAR = "the job lists no event calendar"
NO_EVENT = "no trade was entered on a day with an event"
NO_TRADE = "the view holds no trade"
UNCOVERED = (
    "{} of {} {} entered on a day the event calendar does not cover: no event "
    "lists it and no span holds it"
)


def unknown(book: Book) -> Output:
    said = {"reason": NO_CALENDAR}
    n = len(book.held)
    return Output(
        items={key: item(None, n, book.counted, METHODS[key], said) for key in METHODS}
    )


def none_placed(key: str, placed: int, params: dict) -> dict:
    if placed:
        return {}
    return {"reason": params.get("unknown", NO_EVENT if key == KIND else NO_TRADE)}


def by_kind(found: list, held: list, nets: list) -> tuple[list, list, list]:
    labels, rows, values = [], [], []
    for kinds, row, net in zip(found, held, nets):
        for kind in kinds or ():
            labels.append(kind)
            rows.append(row)
            values.append(net)
    return labels, rows, values


def params_of(missing: int, book: Book) -> dict:
    if not missing:
        return {}
    return {"unknown": UNCOVERED.format(missing, len(book.held), book.counted)}


def underlyings(row: Held) -> frozenset | None:
    names = frozenset(leg["underlying"] for leg in row.legs or ())
    return None if not names or None in names else names


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    book = book_of(view)
    if view.events is None:
        return unknown(book)
    held, nets = list(book.held), book.nets
    found = [view.events.kinds_on(row.entry_date, underlyings(row)) for row in held]
    days = [
        None if kinds is None else ("event" if kinds else "none") for kinds in found
    ]
    labels, kind_held, kind_nets = by_kind(found, held, nets)
    order = KINDS + tuple(sorted(set(labels) - set(KINDS)))
    rows = {
        EVENT_DAY: grouped({"breakdown": "event_day"}, days, held, nets, DAYS),
        KIND: grouped(
            {"breakdown": "kind"},
            labels,
            kind_held,
            kind_nets,
            order,
            split_day([row.entry_date for row in held]),
        ),
    }
    missing = sum(1 for kinds in found if kinds is None)
    params = params_of(missing, book)
    placed = {
        EVENT_DAY: len(held) - missing,
        KIND: sum(1 for kinds in found if kinds),
    }
    items, figures = {}, {}
    for key, breakdown in BREAKDOWNS.items():
        said = params | none_placed(key, placed[key], params)
        items[key] = item(placed[key], len(held), book.counted, METHODS[key], said)
        title, axis = TITLES[key]
        figures[f"{NAME}_{breakdown}"] = mean_bars(
            {None: rows[key]}, title, axis, breakdown=breakdown
        )
    keys = (("breakdown", pa.string()), ("bucket", pa.string()))
    found_rows = rows[EVENT_DAY] + rows[KIND]
    return Output(
        items=items, tables={NAME: table(found_rows, keys)}, figures=drawn(figures)
    )


ANALYSIS = Analysis(
    NAME,
    tuple(METHODS),
    (NAME,),
    tuple(f"{NAME}_{breakdown}" for breakdown in BREAKDOWNS.values()),
    compute,
)
