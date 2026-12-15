import json
from dataclasses import dataclass, field

from ssp_worker.inputs import View

NO_LOG = "the run keeps no decision log to name its adjustments"
OLDER = "the run's engine did not name adjustments: run it again to score them"
RULES = {"stop_loss": "stop loss", "target": "target"}


@dataclass(frozen=True)
class Adjusted:
    labels: list
    groups: list
    reason: str | None = None
    stops: list = field(default_factory=list)


def unnamed(log) -> str | None:
    if log is None:
        return NO_LOG
    kinds = log.column("kind").to_pylist()
    for kind, detail in zip(kinds, log.column("detail").to_pylist()):
        if kind == "lazy_armed" and "on" not in json.loads(detail):
            return OLDER
    return None


def label_of(detail: dict) -> str:
    rule = RULES.get(detail.get("on"), detail.get("on"))
    return f"after {detail.get('by')}'s {rule}"


def opened(event: dict, legs: list, taken: set) -> int | None:
    found = [
        place
        for place, leg in enumerate(legs)
        if place not in taken
        and leg["leg"] == event["leg"]
        and leg["security_id"] == event["security_id"]
        and leg["entry_date"] == event["date"]
        and leg["entry_ts"] >= event["ts"]
    ]
    return min(found, key=lambda place: legs[place]["entry_ts"], default=None)


def stop_of(event: dict, detail: dict, armed: list) -> tuple:
    by, on = detail.get("by"), detail.get("on")
    found = [
        row["ts"]
        for row, named in armed
        if row["date"] == event["date"]
        and row["leg"] == event["leg"]
        and (named.get("by"), named.get("on")) == (by, on)
        and row["ts"] <= event["ts"]
    ]
    return (event["date"], max(found, default=event["ts"]), by, on)


def adjusted(view: View, legs: list) -> Adjusted:
    labels = [None] * len(legs)
    reason = unnamed(view.event_log)
    if reason is not None:
        return Adjusted(labels, [], reason)
    logged = view.event_log.to_pylist()
    armed = [
        (row, json.loads(row["detail"]))
        for row in logged
        if row["kind"] == "lazy_armed"
    ]
    events = [event for event in logged if event["kind"] == "adjustment"]
    taken, groups = set(), {}
    for event in sorted(events, key=lambda event: event["ts"]):
        place = opened(event, legs, taken)
        if place is None:
            continue
        taken.add(place)
        detail = json.loads(event["detail"])
        labels[place] = label_of(detail)
        groups.setdefault(stop_of(event, detail, armed), []).append(place)
    return Adjusted(labels, list(groups.values()), stops=list(groups))
