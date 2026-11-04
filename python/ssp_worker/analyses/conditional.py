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
from ssp_worker.series import days_of

NAME = "conditional"
TRANSITIONS = f"{NAME}_transitions"
REGIMES = f"{NAME}.regimes"
PAISE_PER_RUPEE = 100.0
METHOD = "the headline metrics over each rule regime's days, labels as the run stored"


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days = days_of(view)
    size = len(days.net)
    regimes = sorted({name for labels in days.labels for name in labels})
    if not days.known or not regimes:
        reason = "a day of unknown P&L" if not days.known else "no day has a rule label"
        params = {"reason": reason}
        return Output(items={REGIMES: item(None, size, "regimes", METHOD, params)})
    frame = frame_of(view)
    rows, moves, figures, durations = [], [], {}, {}
    for regime in regimes:
        labels = [found.get(regime) for found in days.labels]
        found = conditional_rows(regime, labels, frame, days.dte)
        rows += found
        moves += transition_rows(regime, labels)
        durations[regime] = mean_durations(labels)
        figures[f"{NAME}_{regime}"] = bars(
            [row["label"] for row in found],
            [row["mean_net_pnl"] / PAISE_PER_RUPEE for row in found],
            f"Mean daily net P&L by {regime}",
            regime,
            "₹ per day",
            [f"{row['days']} days" for row in found],
        )
    labelled = {
        regime: sum(1 for found in days.labels if regime in found) for regime in regimes
    }
    params = {"labelled_days": labelled, "mean_durations": durations}
    return Output(
        items={REGIMES: item(len(regimes), size, "regimes", METHOD, params)},
        tables={
            NAME: conditional_table(rows),
            TRANSITIONS: transition_table(moves),
        },
        figures=figures,
    )


ANALYSIS = Analysis(NAME, (REGIMES,), (NAME, TRANSITIONS), (), compute)
