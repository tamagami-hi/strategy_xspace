import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.lines import lines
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
NO_RANK = f"{NO_HISTORY}, or they do not vary"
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


def last_known(values: np.ndarray) -> float | None:
    known = values[np.isfinite(values)]
    return float(known[-1]) if len(known) else None


def premium_items(market: Market, sessions: float) -> tuple[dict, np.ndarray]:
    lagged = realised_before(market.realised_var, sessions)
    spread = market.iv_open - lagged
    premium = market.iv_open**2 - sessions * market.realised_var
    params = {"annualised": CONVENTION, "sessions_per_year": sessions}
    found = {}
    for key, values, method, reason in (
        (SPREAD, spread, SPREAD_METHOD, NO_LAG),
        (PREMIUM, premium, PREMIUM_METHOD, NO_PAIR),
    ):
        known = values[np.isfinite(values)]
        value = float(known.mean()) if len(known) else None
        said = explained(params, value, reason)
        found[key] = item(value, len(known), "annualised", method, said)
    return found, lagged


def latest(values: np.ndarray, method: str, params: dict, reason: str) -> dict:
    value = last_known(values)
    size = int(np.isfinite(values).sum())
    return item(value, size, "ratio", method, explained(params, value, reason))


def rank_items(market: Market) -> tuple[dict, dict]:
    vix_rank, vix_percentile = ranks(market.vix_close)
    iv_rank, iv_percentile = ranks(market.iv_close)
    params = {"window_sessions": RANK_WINDOW}
    iv_params = params | {"reading": DTE_PATTERN}
    found = {
        VIX_RANK: latest(vix_rank, RANK_METHOD, params, NO_RANK),
        VIX_PERCENTILE: latest(vix_percentile, PERCENTILE_METHOD, params, NO_HISTORY),
        IV_RANK: latest(iv_rank, RANK_METHOD, iv_params, NO_RANK),
        IV_PERCENTILE: latest(iv_percentile, PERCENTILE_METHOD, iv_params, NO_HISTORY),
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
        items={key: item(None, 0, "", NAME, needs=NEEDS_MARKET) for key in ITEMS}
    )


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
    figures = {
        RANK: lines(
            dates,
            {name: optional(values) for name, values in columns.items()},
            "IV rank and percentile, each from the sessions before",
            "session",
            "ratio",
        )
    }
    sessions = view.record["sessions_per_year"]
    if sessions is None:
        params = {"reason": "the run has no sessions per year"}
        items[SPREAD] = item(None, 0, "annualised", SPREAD_METHOD, params)
        items[PREMIUM] = item(None, 0, "annualised", PREMIUM_METHOD, params)
        return Output(items=items, tables=tables, figures=figures)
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
    figures[REALISED] = lines(
        dates,
        {
            "ATM IV at the open": optional(market.iv_open),
            "realised": optional(realised),
        },
        "ATM IV against the day's realised volatility, the realised leg ex post",
        "session",
        "annualised",
    )
    return Output(items=items | found, tables=tables, figures=figures)


ITEMS = (SPREAD, PREMIUM, VIX_RANK, VIX_PERCENTILE, IV_RANK, IV_PERCENTILE)
ANALYSIS = Analysis(NAME, ITEMS, (RANK, REALISED), (RANK, REALISED), compute)
