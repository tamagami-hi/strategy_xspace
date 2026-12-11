from bisect import bisect_left

import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.figures.diagnostics import plain_layout
from ssp_worker.mean_interval import LEVEL, mean_interval
from ssp_worker.report import item
from ssp_worker.series import Market, Trades, rupees

NAME = "options"
PNL_BY_VIX = f"{NAME}.pnl_by_vix_rank"
PNL_BY_IV = f"{NAME}.pnl_by_atm_iv_rank"
TABLE = f"{NAME}_rank_buckets"
EDGES = (0.25, 0.5, 0.75)
BUCKETS = ("0–0.25", "0.25–0.5", "0.5–0.75", "0.75–1")
UNKNOWN = "unknown"
MEASURED = {PNL_BY_VIX: ("vix_rank", "India VIX"), PNL_BY_IV: ("atm_iv_rank", "ATM IV")}
METHOD = (
    "each position's net P&L by the quarter its rank stood in at the previous "
    "session's close, known before its entry: the mean per position with a "
    f"Student-t {LEVEL:.0%} interval, positions taken as independent"
)
NO_RANK = "no position has a rank at the session before its entry"
NO_TRADE = "the view holds no trade"
SCHEMA = pa.schema(
    [
        ("measure", pa.string()),
        ("bucket", pa.string()),
        ("positions", pa.int64()),
        ("days", pa.int64()),
        ("mean_net_pnl", pa.float64()),
        ("ci_low", pa.float64()),
        ("ci_high", pa.float64()),
        ("unknown", pa.string()),
    ]
)


def bucket_of(rank: float) -> str:
    if not np.isfinite(rank):
        return UNKNOWN
    return BUCKETS[int(np.searchsorted(EDGES, rank, side="right"))]


def rank_before(market: Market, values: np.ndarray, day) -> float:
    place = bisect_left(market.dates, day) - 1
    return float(values[place]) if place >= 0 else np.nan


def bucket_row(measure: str, bucket: str, trades: Trades, places: list) -> dict:
    nets = trades.net[places]
    mean, low, high = mean_interval(nets)
    unknown = int(np.isnan(nets).sum())
    return {
        "measure": measure,
        "bucket": bucket,
        "positions": len(places),
        "days": len({trades.dates[place] for place in places}),
        "mean_net_pnl": mean,
        "ci_low": low,
        "ci_high": high,
        "unknown": f"net P&L unknown on {unknown} of {len(places)} {trades.counted}"
        if unknown
        else None,
    }


def bucket_rows(measure: str, buckets: list[str], trades: Trades) -> list[dict]:
    return [
        bucket_row(
            measure,
            bucket,
            trades,
            [place for place, found in enumerate(buckets) if found == bucket],
        )
        for bucket in (*BUCKETS, UNKNOWN)
        if bucket in buckets
    ]


def bucket_item(buckets: list[str], counted: str) -> dict:
    unknown = buckets.count(UNKNOWN)
    ranked = len(buckets) - unknown
    params = {"counted": counted, "unknown": unknown, "edges": list(EDGES)}
    if ranked:
        return item(ranked, len(buckets), counted, METHOD, params)
    said = f"{NO_RANK}: {unknown} of {len(buckets)} {counted}" if buckets else NO_TRADE
    return item(None, len(buckets), counted, METHOD, params | {"reason": said})


def buckets_figure(rows: list[dict]) -> go.Figure | None:
    traces = []
    for measure, legend in MEASURED.values():
        drawn = [
            row
            for row in rows
            if row["measure"] == measure
            and row["mean_net_pnl"] is not None
            and row["bucket"] != UNKNOWN
        ]
        if not drawn:
            continue
        means = [rupees(row["mean_net_pnl"]) for row in drawn]
        highs = [rupees(row["ci_high"]) for row in drawn]
        lows = [rupees(row["ci_low"]) for row in drawn]
        traces.append(
            go.Bar(
                x=[row["bucket"] for row in drawn],
                y=means,
                name=legend,
                error_y={
                    "type": "data",
                    "array": [
                        None if h is None else h - m for h, m in zip(highs, means)
                    ],
                    "arrayminus": [
                        None if lo is None else m - lo for lo, m in zip(lows, means)
                    ],
                },
                hovertext=[
                    f"{row['positions']} positions, {row['days']} days" for row in drawn
                ],
            )
        )
    if not traces:
        return None
    layout = plain_layout(
        "Mean net P&L per position by the rank at the previous close",
        "rank",
        "₹",
    )
    return go.Figure(traces, layout=layout)


def bucket_parts(market: Market, columns: dict, trades: Trades) -> tuple:
    items, rows = {}, []
    for key, (measure, _) in MEASURED.items():
        values = columns[measure]
        buckets = [bucket_of(rank_before(market, values, day)) for day in trades.dates]
        items[key] = bucket_item(buckets, trades.counted)
        rows += bucket_rows(measure, buckets, trades)
    if not rows:
        return items, {}, {}
    figure = buckets_figure(rows)
    tables = {TABLE: pa.Table.from_pylist(rows, schema=SCHEMA)}
    return items, tables, {} if figure is None else {TABLE: figure}
