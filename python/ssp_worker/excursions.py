from collections import Counter
from dataclasses import dataclass

import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.figures.diagnostics import plain_layout
from ssp_worker.inputs import View
from ssp_worker.series import PAISE_PER_RUPEE, Trades

UNMATCHED = "its legs could not be matched to it"
NO_CREDIT = "no credit received: its legs took in no net premium"
NO_PATH = (
    "the 1-second path gives no MAE and MFE: it holds overnight, another book "
    "held legs beside it, or the path does not cover it"
)
PERCENT = 100.0
SCHEMA = pa.schema(
    [
        ("position", pa.int64()),
        ("entry_date", pa.date32()),
        ("net_pnl", pa.float64()),
        ("credit", pa.float64()),
        ("mae", pa.float64()),
        ("mfe", pa.float64()),
        ("mae_pct_of_credit", pa.float64()),
        ("mfe_pct_of_credit", pa.float64()),
        ("unknown", pa.string()),
    ]
)


@dataclass(frozen=True)
class Credits:
    values: np.ndarray
    reasons: tuple[str | None, ...]


def premium(leg: dict) -> float:
    if leg["entry_price"] is None:
        return np.nan
    return float(-leg["side"] * leg["entry_price"] * leg["quantity"])


def holds(position: dict, leg: dict) -> bool:
    start, end, entered = position["entry_ts"], position["exit_ts"], leg["entry_ts"]
    if entered < start:
        return False
    if end is None:
        return True
    left = leg["exit_ts"]
    inside = entered < end or entered == start
    return inside and left is not None and left <= end


def credit_of(premiums: list[float]) -> tuple[float, str | None]:
    total = float(np.sum(premiums))
    if np.isnan(total):
        return np.nan, UNMATCHED
    return (total, None) if total > 0 else (np.nan, NO_CREDIT)


def credits_of(view: View) -> Credits:
    legs = sorted(
        view.trades.to_pylist(), key=lambda row: (row["entry_ts"], row["trade_id"])
    )
    if view.positions is None:
        found = [credit_of([premium(leg)]) for leg in legs]
    else:
        found = position_credits(view.positions.to_pylist(), legs)
    values = np.array([value for value, _ in found], dtype=np.float64)
    return Credits(values, tuple(reason for _, reason in found))


def position_credits(positions: list[dict], legs: list[dict]) -> list:
    positions = sorted(positions, key=lambda row: (row["entry_ts"], row["position"]))
    owned: dict[int, list[float]] = {row["position"]: [] for row in positions}
    for leg in legs:
        owners = [row["position"] for row in positions if holds(row, leg)]
        if len(owners) == 1:
            owned[owners[0]].append(premium(leg))
    return [
        credit_of(owned[row["position"]])
        if len(owned[row["position"]]) == row["legs"]
        else (np.nan, UNMATCHED)
        for row in positions
    ]


def shares(trades: Trades, credits: Credits) -> tuple[np.ndarray, np.ndarray, list]:
    with np.errstate(invalid="ignore", divide="ignore"):
        mae = PERCENT * trades.mae / credits.values
        mfe = PERCENT * trades.mfe / credits.values
    reasons = [
        NO_PATH if np.isnan(low) or np.isnan(high) else reason
        for low, high, reason in zip(trades.mae, trades.mfe, credits.reasons)
    ]
    return mae, mfe, reasons


def known_or_none(value: float) -> float | None:
    return None if np.isnan(value) else float(value)


def excursion_table(trades: Trades, credits: Credits) -> pa.Table:
    mae, mfe, reasons = shares(trades, credits)
    rows = [
        {
            "position": place + 1,
            "entry_date": trades.dates[place],
            "net_pnl": known_or_none(trades.net[place]),
            "credit": known_or_none(credits.values[place]),
            "mae": known_or_none(trades.mae[place]),
            "mfe": known_or_none(trades.mfe[place]),
            "mae_pct_of_credit": None if reasons[place] else known_or_none(mae[place]),
            "mfe_pct_of_credit": None if reasons[place] else known_or_none(mfe[place]),
            "unknown": reasons[place],
        }
        for place in range(len(trades.net))
    ]
    return pa.Table.from_pylist(rows, schema=SCHEMA)


def excursion_figure(trades: Trades, credits: Credits) -> go.Figure | None:
    mae, mfe, reasons = shares(trades, credits)
    drawn = np.array([reason is None for reason in reasons], dtype=bool)
    if not drawn.any():
        return None
    traces = []
    for name, chosen in (("winners", trades.net > 0), ("losers", trades.net <= 0)):
        picked = drawn & chosen
        traces.append(
            go.Scatter(
                x=mae[picked].tolist(),
                y=mfe[picked].tolist(),
                mode="markers",
                name=name,
                text=[
                    f"₹{credit / PAISE_PER_RUPEE:,.0f} credit"
                    for credit in credits.values[picked]
                ],
            )
        )
    noun = "position" if trades.counted == "positions" else "leg"
    layout = plain_layout(
        f"MAE against MFE of each {noun}, % of the credit received",
        "MAE, % of credit",
        "MFE, % of credit",
    )
    return go.Figure(traces, layout=layout)


def unknown_counts(trades: Trades, credits: Credits) -> dict[str, int]:
    _, _, reasons = shares(trades, credits)
    return dict(Counter(reason for reason in reasons if reason is not None))
