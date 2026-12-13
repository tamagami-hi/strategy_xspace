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
VIX_RANK = f"{NAME}.vix_rank"
VIX_PERCENTILE = f"{NAME}.vix_percentile"
IV_RANK = f"{NAME}.atm_iv_rank"
IV_PERCENTILE = f"{NAME}.atm_iv_percentile"
RANK = f"{NAME}_rank"
RANK_WINDOW = 252
FEWEST_HISTORY = 20
RANK_METHOD = (
    f"where the close stands in its range over up to {RANK_WINDOW} sessions, at "
    f"least {FEWEST_HISTORY} before it"
)
PERCENTILE_METHOD = (
    f"share of up to {RANK_WINDOW} sessions before it that closed below, at least "
    f"{FEWEST_HISTORY}"
)
DTE_PATTERN = "the nearest expiry's ATM IV carries a DTE pattern; India VIX does not"
NO_HISTORY = f"no known value has {FEWEST_HISTORY} known sessions before it"
FLAT = "the sessions ranked do not vary"
IV_NEEDS = "an ATM IV needs a risk-free rate in force and a quote"
RATIO, ANNUALISED = "ratio", "annualised"
MEASURES = {
    SPREAD_HOLD: (ANNUALISED, SPREAD_METHOD),
    PREMIUM_HOLD: (ANNUALISED, PREMIUM_METHOD),
    VIX_RANK: (RATIO, RANK_METHOD),
    VIX_PERCENTILE: (RATIO, PERCENTILE_METHOD),
    IV_RANK: (RATIO, RANK_METHOD),
    IV_PERCENTILE: (RATIO, PERCENTILE_METHOD),
}
LEGEND = {
    "vix_rank": "India VIX rank",
    "vix_percentile": "India VIX percentile",
    "atm_iv_rank": "ATM IV rank",
    "atm_iv_percentile": "ATM IV percentile",
}
RANK_TITLE = "IV rank and percentile, each from the sessions before"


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


def why_no_iv(moment: str, values: np.ndarray, reason: str) -> str:
    known = int(np.isfinite(values).sum())
    if known == len(values):
        return reason
    counted = (
        f"the ATM IV at the {moment} is known on {known} of {len(values)} sessions: "
        f"{IV_NEEDS}"
    )
    return f"{reason}; {counted}" if known else counted


def run_only(market: Market, values: np.ndarray) -> np.ndarray:
    return np.where(market.reported(market.dates), values, np.nan)


def latest(key: str, market: Market, values: np.ndarray, params: dict, reason: str):
    unit, method = MEASURES[key]
    known = np.flatnonzero(np.isfinite(values))
    if len(known) == 0:
        return item(None, 0, unit, method, params | {"reason": reason})
    last = known[-1]
    dated = params | {"date": market.dates[last].isoformat()}
    return item(float(values[last]), len(known), unit, method, dated)


def rank_items(market: Market) -> tuple[dict, dict]:
    vix_ranks, iv_ranks = ranks(market.vix_close), ranks(market.iv_close)
    vix_rank, vix_percentile = (run_only(market, v) for v in vix_ranks)
    iv_rank, iv_percentile = (run_only(market, v) for v in iv_ranks)
    params = {"window_sessions": RANK_WINDOW}
    iv_params = params | {"reading": DTE_PATTERN}
    shown = market.reported(market.dates)
    no_iv = why_no_iv("close", market.iv_close[shown], NO_HISTORY)
    vix_flat = FLAT if np.isfinite(vix_percentile).any() else NO_HISTORY
    iv_flat = FLAT if np.isfinite(iv_percentile).any() else no_iv
    found = {
        VIX_RANK: latest(VIX_RANK, market, vix_rank, params, vix_flat),
        VIX_PERCENTILE: latest(
            VIX_PERCENTILE, market, vix_percentile, params, NO_HISTORY
        ),
        IV_RANK: latest(IV_RANK, market, iv_rank, iv_params, iv_flat),
        IV_PERCENTILE: latest(IV_PERCENTILE, market, iv_percentile, iv_params, no_iv),
    }
    columns = {
        "vix_rank": vix_rank,
        "vix_percentile": vix_percentile,
        "atm_iv_rank": iv_rank,
        "atm_iv_percentile": iv_percentile,
    }
    return found, columns


def needs_market() -> Output:
    return Output(
        items={
            key: item(None, 0, unit, method, needs=NEEDS_MARKET)
            for key, (unit, method) in MEASURES.items()
        }
    )


def rank_figure(dates: list[str], columns: dict) -> go.Figure:
    series = {LEGEND[name]: known_list(values) for name, values in columns.items()}
    return lines(dates, series, RANK_TITLE, "session", RATIO)


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    market = market_of(view)
    if market is None:
        return needs_market()
    items, columns = rank_items(market)
    shown = market.reported(market.dates)
    days = [day for day, kept in zip(market.dates, shown) if kept]
    dates = [day.isoformat() for day in days]
    columns = {name: values[shown] for name, values in columns.items()}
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
        items=with_warm_up(items | found, market),
        tables=tables | held_tables,
        figures=drawn(figures | held_figures),
    )


ITEMS = tuple(MEASURES)
ANALYSIS = Analysis(NAME, ITEMS, (RANK, HELD), (RANK, HELD), compute)
