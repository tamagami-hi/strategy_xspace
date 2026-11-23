import numpy as np
import plotly.graph_objects as go

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.conditional import (
    conditional_rows,
    conditional_table,
    mean_durations,
    transition_rows,
    transition_table,
)
from ssp_worker.figures.bars import bars
from ssp_worker.headline import frame_of
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import Days, days_of

NAME = "conditional"
TRANSITIONS = f"{NAME}_transitions"
REGIMES = f"{NAME}.regimes"
PAISE_PER_RUPEE = 100.0
METHOD = "the headline metrics over each rule regime's days, labels as the run stored"
UNREAD = (
    "days of unknown P&L: {} of {}; a label that holds one shows no P&L, and no "
    "label's share of the total is known"
)


def rupees(value: float | None) -> float | None:
    return None if value is None else value / PAISE_PER_RUPEE


def mean_bars(regime: str, rows: list[dict]) -> go.Figure:
    return bars(
        [row["label"] for row in rows],
        [rupees(row["mean_net_pnl"]) for row in rows],
        f"Mean daily net P&L by {regime}",
        regime,
        "₹ per day",
        [f"{row['days']} days" for row in rows],
    )


def reading_of(days: Days) -> dict:
    unknown = int(np.isnan(days.net).sum())
    return {"reading": UNREAD.format(unknown, len(days.net))} if unknown else {}


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days = days_of(view)
    size = len(days.net)
    regimes = sorted({name for labels in days.labels for name in labels})
    if not regimes:
        params = {"reason": "no day has a rule label"}
        return Output(items={REGIMES: item(None, size, "regimes", METHOD, params)})
    frame = frame_of(view)
    rows, moves, figures, durations = [], [], {}, {}
    for regime in regimes:
        labels = [found.get(regime) for found in days.labels]
        found = conditional_rows(regime, labels, frame, days.dte)
        rows += found
        moves += transition_rows(regime, labels)
        durations[regime] = mean_durations(labels)
        if any(row["mean_net_pnl"] is not None for row in found):
            figures[f"{NAME}_{regime}"] = mean_bars(regime, found)
    labelled = {
        regime: sum(1 for found in days.labels if regime in found) for regime in regimes
    }
    params = {"labelled_days": labelled, "mean_durations": durations}
    params |= reading_of(days)
    return Output(
        items={REGIMES: item(len(regimes), size, "regimes", METHOD, params)},
        tables={
            NAME: conditional_table(rows),
            TRANSITIONS: transition_table(moves),
        },
        figures=figures,
    )


ANALYSIS = Analysis(NAME, (REGIMES,), (NAME, TRANSITIONS), (), compute)
