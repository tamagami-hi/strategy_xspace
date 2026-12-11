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
from ssp_worker.figures.bars import mean_bars
from ssp_worker.headline import frame_of
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import Days, days_of, rupees

NAME = "conditional"
TRANSITIONS = f"{NAME}_transitions"
REGIMES = f"{NAME}.regimes"
NAMES = {
    "vix_bucket": "India VIX band",
    "realised_vol_tercile": "realised volatility third",
    "gap": "opening gap",
}
ORDER = ("low", "mid", "high", "down", "flat", "up")
METHOD = (
    "the headline metrics over each rule regime's days, labels as the run stored, "
    "the mean daily net P&L with a Student-t 95% interval"
)
UNREAD = (
    "days of unknown P&L: {} of {}; a label that holds one shows no P&L, and no "
    "label's share of the total is known"
)


def regime_name(regime: str) -> str:
    return NAMES.get(regime, regime.replace("_", " "))


def place(row: dict) -> tuple[int, str]:
    label = row["label"]
    return (ORDER.index(label) if label in ORDER else len(ORDER), label)


def regime_bars(regime: str, rows: list[dict]) -> go.Figure:
    named = regime_name(regime)
    placed = sorted(rows, key=place)
    return mean_bars(
        [row["label"] for row in placed],
        [rupees(row["mean_net_pnl"]) for row in placed],
        [rupees(row["ci_low"]) for row in placed],
        [rupees(row["ci_high"]) for row in placed],
        f"Mean daily net P&L by {named}, with its 95% interval",
        named,
        "₹ per day",
        [f"{row['days']} days" for row in placed],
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
            figures[f"{NAME}_{regime}"] = regime_bars(regime, found)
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
