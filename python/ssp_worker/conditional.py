import itertools

import numpy as np
import pyarrow as pa

from ssp_worker.headline import Frame, measures
from ssp_worker.mean_interval import mean_interval
from ssp_worker.report import known

MEASURED = (
    "net_pnl",
    "trades",
    "days_traded",
    "pi",
    "win_rate",
    "avg_win",
    "avg_loss",
    "profit_factor",
    "best_day",
    "worst_day",
    "max_drawdown",
    "sharpe",
    "calmar",
)
SCHEMA = pa.schema(
    [
        ("regime", pa.string()),
        ("label", pa.string()),
        ("days", pa.int64()),
        ("share_of_net_pnl", pa.float64()),
        ("mean_net_pnl", pa.float64()),
        ("ci_low", pa.float64()),
        ("ci_high", pa.float64()),
        ("median_net_pnl", pa.float64()),
        ("sd_net_pnl", pa.float64()),
        ("mean_dte", pa.float64()),
    ]
    + [(name, pa.float64()) for name in MEASURED]
)
TRANSITIONS = pa.schema(
    [
        ("regime", pa.string()),
        ("from_label", pa.string()),
        ("to_label", pa.string()),
        ("count", pa.int64()),
        ("share", pa.float64()),
    ]
)


def label_row(
    regime: str, label: str, frame: Frame, dte: np.ndarray, places: np.ndarray
) -> dict:
    found = measures(frame, places[None, :])
    nets = frame.net[places]
    total = frame.net.sum()
    spread = nets.std(ddof=1) if len(nets) > 1 else np.nan
    _, low, high = mean_interval(nets)
    row = {
        "regime": regime,
        "label": label,
        "days": len(places),
        "share_of_net_pnl": known(nets.sum() / total) if total else None,
        "mean_net_pnl": known(nets.mean()),
        "ci_low": low,
        "ci_high": high,
        "median_net_pnl": known(np.median(nets)),
        "sd_net_pnl": known(spread),
        "mean_dte": known(np.nanmean(dte[places]))
        if np.isfinite(dte[places]).any()
        else None,
    }
    return row | {name: known(found[name][0]) for name in MEASURED}


def conditional_rows(
    regime: str, labels: list, frame: Frame, dte: np.ndarray
) -> list[dict]:
    names = sorted({label for label in labels if label is not None})
    marks = np.array(labels, dtype=object)
    return [
        label_row(regime, name, frame, dte, np.flatnonzero(marks == name))
        for name in names
    ]


def transition_rows(regime: str, labels: list) -> list[dict]:
    pairs = [
        (first, second)
        for first, second in itertools.pairwise(labels)
        if first is not None and second is not None
    ]
    rows = []
    for origin in sorted({first for first, _ in pairs}):
        leaving = [second for first, second in pairs if first == origin]
        for target in sorted(set(leaving)):
            count = leaving.count(target)
            rows.append(
                {
                    "regime": regime,
                    "from_label": origin,
                    "to_label": target,
                    "count": count,
                    "share": count / len(leaving),
                }
            )
    return rows


def mean_durations(labels: list) -> dict[str, float]:
    runs: dict[str, list[int]] = {}
    current, length = None, 0
    for label in labels + [None]:
        if label == current:
            length += 1
            continue
        if current is not None:
            runs.setdefault(current, []).append(length)
        current, length = label, 1
    return {name: sum(found) / len(found) for name, found in sorted(runs.items())}


def conditional_table(rows: list[dict]) -> pa.Table:
    return pa.Table.from_pylist(rows, schema=SCHEMA)


def transition_table(rows: list[dict]) -> pa.Table:
    return pa.Table.from_pylist(rows, schema=TRANSITIONS)
