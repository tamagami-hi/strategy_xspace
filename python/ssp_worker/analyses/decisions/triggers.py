import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions.adjusted import Adjusted, adjusted
from ssp_worker.analyses.decisions.drawn import drawn, mean_bars
from ssp_worker.analyses.decisions.held import held_of
from ssp_worker.analyses.decisions.stats import (
    SMALL_SAMPLE,
    SUMMARY,
    grouped,
    small_text,
    unread,
)
from ssp_worker.inputs import View
from ssp_worker.mean_interval import day_interval
from ssp_worker.report import item

NAME = "triggers"
RE_ENTRIES = f"{NAME}.re_entries"
RE_ENTRY_NET = f"{NAME}.re_entry_net_pnl"
REASON_FIGURE = f"{NAME}_exit_reason"
RE_ENTRY_FIGURE = f"{NAME}_re_entry"
ADJUSTMENTS = f"{NAME}.adjustments"
ADJUSTMENT_NET = f"{NAME}.adjustment_net_pnl"
ADJUSTMENT_FIGURE = f"{NAME}_adjustment"
MOST_RE_ENTRIES = 3
FIRST = "first entry"
COUNT_METHOD = "legs entered again by a re-entry rule, of every leg"
NET_METHOD = (
    "mean net P&L after costs of each re-entered leg, Student 95% interval with "
    "the legs clustered by entry day"
)
ADJUSTED_METHOD = (
    "adjustments made, each a stop or a target that opened lazy legs, named in the "
    "run's decision log; n counts the legs they opened"
)
ADJUSTED_NET_METHOD = (
    "the added legs' net P&L: mean net P&L after costs of the lazy legs each "
    "adjustment opened, summed per adjustment, Student 95% interval with the "
    "adjustments clustered by day; the stopped leg's path after its stop is not "
    "counted, and what those legs moved in an overall rule is not undone"
)
NO_ADJUSTMENT = "no adjustment was made"
NONE_RE_ENTERED = "no leg was re-entered"
PER_LEG = "₹ per leg, mean with its 95% interval clustered by day"


def re_entry_label(count) -> str | None:
    if count is None:
        return None
    if count == 0:
        return FIRST
    if count >= MOST_RE_ENTRIES:
        return f"re-entry {MOST_RE_ENTRIES}+"
    return f"re-entry {count}"


def legs_rows(keys: dict, labels: list, held: list, nets: list, order=None) -> list:
    rows = grouped(keys, labels, held, nets, order)
    return [
        {("legs" if key == "positions" else key): value for key, value in row.items()}
        for row in rows
    ]


def re_entry_item(legs: list, nets: list) -> dict:
    picked = [
        (net, leg["entry_date"])
        for leg, net in zip(legs, nets)
        if (leg["re_entry_count"] or 0) > 0
    ]
    chosen = [net for net, _ in picked]
    reason = unread(nets, "legs")
    if reason is None and not chosen:
        reason = NONE_RE_ENTERED
    if reason is not None:
        return item(None, len(chosen), "paise", NET_METHOD, {"reason": reason})
    mean, low, high = day_interval(chosen, [day for _, day in picked])
    params = (
        {"reading": small_text("re-entered legs")} if len(chosen) < SMALL_SAMPLE else {}
    )
    ci = None if low is None else [low, high]
    return item(mean, len(chosen), "paise", NET_METHOD, params, ci)


def adjustment_items(found: Adjusted, legs: list, nets: list) -> dict:
    if found.reason is not None:
        params = {"reason": found.reason}
        return {
            ADJUSTMENTS: item(None, 0, "adjustments", ADJUSTED_METHOD, params),
            ADJUSTMENT_NET: item(None, 0, "paise", ADJUSTED_NET_METHOD, params),
        }
    count = len(found.groups)
    opened = sum(len(group) for group in found.groups)
    added = [float(np.sum([nets[place] for place in group])) for group in found.groups]
    days = [legs[group[0]]["entry_date"] for group in found.groups]
    reason = unread(added, "adjustments")
    if reason is None and not added:
        reason = NO_ADJUSTMENT
    scored = item(None, count, "paise", ADJUSTED_NET_METHOD, {"reason": reason})
    if reason is None:
        mean, low, high = day_interval(added, days)
        params = {"reading": small_text("adjustments")} if count < SMALL_SAMPLE else {}
        ci = None if low is None else [low, high]
        scored = item(mean, count, "paise", ADJUSTED_NET_METHOD, params, ci)
    return {
        ADJUSTMENTS: item(count, opened, "adjustments", ADJUSTED_METHOD),
        ADJUSTMENT_NET: scored,
    }


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    legs = sorted(
        view.trades.to_pylist(), key=lambda row: (row["entry_ts"], row["trade_id"])
    )
    held = [held_of(leg, (leg,)) for leg in legs]
    nets = [row.net for row in held]
    reasons = legs_rows(
        {"breakdown": "exit_reason"}, [leg["exit_reason"] for leg in legs], held, nets
    )
    order = [FIRST] + [re_entry_label(count) for count in range(1, MOST_RE_ENTRIES + 1)]
    labels = [re_entry_label(leg["re_entry_count"]) for leg in legs]
    entries = legs_rows({"breakdown": "re_entry"}, labels, held, nets, order)
    found = adjusted(view, legs)
    adjustments = legs_rows({"breakdown": "adjustment"}, found.labels, held, nets)
    re_entered = sum(1 for leg in legs if (leg["re_entry_count"] or 0) > 0)
    columns = [("breakdown", pa.string()), ("bucket", pa.string())]
    columns += [
        ("legs" if name == "positions" else name, kind) for name, kind in SUMMARY
    ]
    figures = {
        REASON_FIGURE: mean_bars(
            {None: reasons},
            "Net P&L per leg by its exit rule",
            "exit rule",
            PER_LEG,
            "legs",
        ),
        RE_ENTRY_FIGURE: mean_bars(
            {None: entries},
            "Net P&L per leg by re-entry",
            "entry",
            PER_LEG,
            "legs",
        ),
        ADJUSTMENT_FIGURE: mean_bars(
            {None: adjustments},
            "Net P&L per adjusted leg by the rule that opened it",
            "adjustment",
            PER_LEG,
            "legs",
        ),
    }
    return Output(
        items={
            RE_ENTRIES: item(re_entered, len(legs), "legs", COUNT_METHOD),
            RE_ENTRY_NET: re_entry_item(legs, nets),
        }
        | adjustment_items(found, legs, nets),
        tables={
            NAME: pa.Table.from_pylist(
                reasons + entries + adjustments, schema=pa.schema(columns)
            )
        },
        figures=drawn(figures),
    )


ANALYSIS = Analysis(
    NAME,
    (RE_ENTRIES, RE_ENTRY_NET, ADJUSTMENTS, ADJUSTMENT_NET),
    (NAME,),
    (REASON_FIGURE, RE_ENTRY_FIGURE, ADJUSTMENT_FIGURE),
    compute,
)
