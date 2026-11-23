import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.lines import any_known, drawn, lines
from ssp_worker.inputs import View
from ssp_worker.report import explained, item
from ssp_worker.series import Market, market_of

NAME = "options"
SPREAD = f"{NAME}.iv_minus_realised"
PREMIUM = f"{NAME}.variance_premium"
VIX_RANK = f"{NAME}.vix_rank"
VIX_PERCENTILE = f"{NAME}.vix_percentile"
IV_RANK = f"{NAME}.atm_iv_rank"
IV_PERCENTILE = f"{NAME}.atm_iv_percentile"
REALISED = f"{NAME}_iv_realised"
RANK = f"{NAME}_rank"
LOOKBACK = 5
RANK_WINDOW = 252
FEWEST_HISTORY = 20
NEEDS_MARKET = "market table"
CONVENTION = "√(A × the day's realised variance), A the run's sessions per year"
SPREAD_METHOD = (
    f"mean ATM IV at the open less the realised volatility of the {LOOKBACK} "
    "sessions before: ex ante"
)
PREMIUM_METHOD = (
    "mean of ATM IV squared at the open less the same day's annualised realised "
    "variance: ex post, for evaluation only, never a signal"
)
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
    SPREAD: (ANNUALISED, SPREAD_METHOD),
    PREMIUM: (ANNUALISED, PREMIUM_METHOD),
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
IV_LINE, REALISED_LINE = "ATM IV at the open", "Realised"
RANK_TITLE = "IV rank and percentile, each from the sessions before"
REALISED_TITLES = {
    (True, True): (
        "ATM IV against the day's realised volatility, the realised leg ex post"
    ),
    (True, False): IV_LINE,
    (False, True): "The day's realised volatility, ex post",
}
NO_PAIR = "no day has both the ATM IV and the realised variance"
NO_LAG = f"no day has the ATM IV and {LOOKBACK} sessions of realised variance before it"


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


def realised_before(realised: np.ndarray, sessions: float) -> np.ndarray:
    found = np.full(len(realised), np.nan)
    for place in range(LOOKBACK, len(realised)):
        found[place] = np.sqrt(sessions * realised[place - LOOKBACK : place].mean())
    return found


def optional(values: np.ndarray) -> list:
    return [None if np.isnan(value) else float(value) for value in values]


def why_no_iv(moment: str, values: np.ndarray, reason: str) -> str:
    known = int(np.isfinite(values).sum())
    if known == len(values):
        return reason
    counted = (
        f"the ATM IV at the {moment} is known on {known} of {len(values)} sessions: "
        f"{IV_NEEDS}"
    )
    return f"{reason}; {counted}" if known else counted


def premium_items(market: Market, sessions: float) -> tuple[dict, np.ndarray]:
    lagged = realised_before(market.realised_var, sessions)
    spread = market.iv_open - lagged
    premium = market.iv_open**2 - sessions * market.realised_var
    params = {"annualised": CONVENTION, "sessions_per_year": sessions}
    found = {}
    for key, values, reason in ((SPREAD, spread, NO_LAG), (PREMIUM, premium, NO_PAIR)):
        known = values[np.isfinite(values)]
        value = float(known.mean()) if len(known) else None
        said = explained(params, value, why_no_iv("open", market.iv_open, reason))
        unit, method = MEASURES[key]
        found[key] = item(value, len(known), unit, method, said)
    return found, lagged


def latest(key: str, market: Market, values: np.ndarray, params: dict, reason: str):
    unit, method = MEASURES[key]
    known = np.flatnonzero(np.isfinite(values))
    if len(known) == 0:
        return item(None, 0, unit, method, params | {"reason": reason})
    last = known[-1]
    dated = params | {"date": market.dates[last].isoformat()}
    return item(float(values[last]), len(known), unit, method, dated)


def rank_items(market: Market) -> tuple[dict, dict]:
    vix_rank, vix_percentile = ranks(market.vix_close)
    iv_rank, iv_percentile = ranks(market.iv_close)
    params = {"window_sessions": RANK_WINDOW}
    iv_params = params | {"reading": DTE_PATTERN}
    no_iv = why_no_iv("close", market.iv_close, NO_HISTORY)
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
    series = {LEGEND[name]: optional(values) for name, values in columns.items()}
    return lines(dates, series, RANK_TITLE, "session", RATIO)


def realised_figure(dates: list[str], iv_open: list, realised: list) -> go.Figure:
    known = (any_known(iv_open), any_known(realised))
    series = {IV_LINE: iv_open, REALISED_LINE: realised}
    title = REALISED_TITLES.get(known, "")
    return lines(dates, series, title, "session", ANNUALISED)


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    market = market_of(view)
    if market is None:
        return needs_market()
    items, columns = rank_items(market)
    dates = [day.isoformat() for day in market.dates]
    tables = {
        RANK: pa.table(
            {"date": list(market.dates)}
            | {
                name: pa.array(optional(values), pa.float64())
                for name, values in columns.items()
            }
        )
    }
    figures = {RANK: rank_figure(dates, columns)}
    sessions = view.record["sessions_per_year"]
    if sessions is None:
        params = {"reason": "the run has no sessions per year"}
        items[SPREAD] = item(None, 0, ANNUALISED, SPREAD_METHOD, params)
        items[PREMIUM] = item(None, 0, ANNUALISED, PREMIUM_METHOD, params)
        return Output(items=items, tables=tables, figures=drawn(figures))
    found, lagged = premium_items(market, sessions)
    realised = np.sqrt(sessions * market.realised_var)
    tables[REALISED] = pa.table(
        {
            "date": list(market.dates),
            "iv_open": pa.array(optional(market.iv_open), pa.float64()),
            "realised": pa.array(optional(realised), pa.float64()),
            "realised_before": pa.array(optional(lagged), pa.float64()),
        }
    )
    figures[REALISED] = realised_figure(
        dates, optional(market.iv_open), optional(realised)
    )
    return Output(items=items | found, tables=tables, figures=drawn(figures))


ITEMS = tuple(MEASURES)
ANALYSIS = Analysis(NAME, ITEMS, (RANK, REALISED), (RANK, REALISED), compute)
