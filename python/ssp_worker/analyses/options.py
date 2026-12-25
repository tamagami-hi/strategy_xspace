import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.options_held import (
    HELD,
    PREMIUM_HOLD,
    PREMIUM_METHOD,
    SPREAD_HOLD,
    SPREAD_METHOD,
    hold_parts,
)
from ssp_worker.figures.lines import drawn, lines
from ssp_worker.inputs import View
from ssp_worker.report import item, known_list
from ssp_worker.series import (
    NEEDS_MARKET,
    Market,
    market_of,
    with_warm_up,
)

NAME = "options"
RANK = f"{NAME}_rank"
RANK_WINDOW = 252
FEWEST_HISTORY = 20
RATIO, ANNUALISED = "ratio", "annualised"
MEASURES = {
    SPREAD_HOLD: (ANNUALISED, SPREAD_METHOD),
    PREMIUM_HOLD: (ANNUALISED, PREMIUM_METHOD),
}
LEGEND = {
    "vix_rank": "India VIX, its place from its lowest to its highest",
    "vix_percentile": "India VIX, the share of earlier days below it",
    "atm_iv_rank": "option volatility, its place from its lowest to its highest",
    "atm_iv_percentile": "option volatility, the share of earlier days below it",
}
RANK_TITLE = "How high volatility stood against the days before"


def ranks(values: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    rank = np.full(len(values), np.nan)
    percentile = np.full(len(values), np.nan)
    for place, value in enumerate(values):
        before = values[max(0, place - RANK_WINDOW) : place]
        before = before[np.isfinite(before)]
        if len(before) < FEWEST_HISTORY or not np.isfinite(value):
            continue
        low, high = min(before.min(), value), max(before.max(), value)
        if high > low:
            rank[place] = (value - low) / (high - low)
        percentile[place] = (before < value).mean()
    return rank, percentile


def run_only(market: Market, values: np.ndarray) -> np.ndarray:
    return np.where(market.reported(market.dates), values, np.nan)


def rank_columns(market: Market) -> dict:
    vix_rank, vix_percentile = (run_only(market, v) for v in ranks(market.vix_close))
    iv_rank, iv_percentile = (run_only(market, v) for v in ranks(market.iv_close))
    return {
        "vix_rank": vix_rank,
        "vix_percentile": vix_percentile,
        "atm_iv_rank": iv_rank,
        "atm_iv_percentile": iv_percentile,
    }


def needs_market() -> Output:
    return Output(
        items={
            key: item(None, 0, unit, method, needs=NEEDS_MARKET)
            for key, (unit, method) in MEASURES.items()
        }
    )


def rank_figure(dates: list[str], columns: dict) -> go.Figure:
    series = {LEGEND[name]: known_list(values) for name, values in columns.items()}
    return lines(dates, series, RANK_TITLE, "trading day", "0 lowest, 1 highest")


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    market = market_of(view)
    if market is None:
        return needs_market()
    shown = market.reported(market.dates)
    days = [day for day, kept in zip(market.dates, shown) if kept]
    dates = [day.isoformat() for day in days]
    columns = {name: values[shown] for name, values in rank_columns(market).items()}
    tables = {
        RANK: pa.table(
            {"date": days}
            | {
                name: pa.array(known_list(values), pa.float64())
                for name, values in columns.items()
            }
        )
    }
    figures = {RANK: rank_figure(dates, columns)}
    found, held_tables, held_figures = hold_parts(view)
    return Output(
        items=with_warm_up(found, market),
        tables=tables | held_tables,
        figures=drawn(figures | held_figures),
    )


ITEMS = tuple(MEASURES)
ANALYSIS = Analysis(NAME, ITEMS, (RANK, HELD), (RANK, HELD), compute)
