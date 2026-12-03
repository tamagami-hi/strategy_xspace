import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.lines import any_known, drawn, lines
from ssp_worker.inputs import View
from ssp_worker.report import explained, item, known_list
from ssp_worker.series import NEEDS_MARKET, Market, market_of, with_warm_up
from ssp_worker.volatility import close_to_close, open_to_next_open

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
CLOSE_TO_CLOSE = (
    "√(A × the mean of r²), r a session's close-to-close log return, over the "
    f"{LOOKBACK} returns that end at the previous close; A the run's sessions per "
    "year"
)
NIGHT_AFTER = (
    "√(A × r²), r the spot's log return from a session's open to the next "
    "session's open: the session and the night after it, which IV at the open "
    "prices, never the night before (ANA-34); A the run's sessions per year"
)
SPREAD_METHOD = (
    f"mean ATM IV at the open less the close-to-close realised volatility of the "
    f"{LOOKBACK} sessions before, overnight moves included: ex ante"
)
PREMIUM_METHOD = (
    "mean of ATM IV squared at a session's open less A × the squared log return "
    "of the spot from that open to the next session's open (the session and the "
    "night after): ex post, for evaluation only, never a signal"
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
IV_LINE, REALISED_LINE = "ATM IV at the open", "Realised, open to the next open"
RANK_TITLE = "IV rank and percentile, each from the sessions before"
REALISED_TITLES = {
    (True, True): (
        "ATM IV against the volatility realised to the next open, the realised leg "
        "ex post"
    ),
    (True, False): IV_LINE,
    (False, True): "The volatility realised from each open to the next, ex post",
}
NO_PAIR = "no day has both the ATM IV and the return to the next session's open"
NO_LAG = f"no day has the ATM IV and {LOOKBACK} close-to-close returns before it"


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


def premium_items(market: Market, sessions: float) -> tuple[dict, np.ndarray]:
    lagged = realised_before(close_to_close(market) ** 2, sessions)
    iv_open = run_only(market, market.iv_open)
    spread = iv_open - lagged
    premium = iv_open**2 - sessions * open_to_next_open(market) ** 2
    shown = market.reported(market.dates)
    pairs = (
        (SPREAD, spread, NO_LAG, CLOSE_TO_CLOSE),
        (PREMIUM, premium, NO_PAIR, NIGHT_AFTER),
    )
    found = {}
    for key, values, reason, convention in pairs:
        params = {"annualised": convention, "sessions_per_year": sessions}
        known = values[np.isfinite(values)]
        value = float(known.mean()) if len(known) else None
        no_iv = why_no_iv("open", market.iv_open[shown], reason)
        said = explained(params, value, no_iv)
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
    vix_rank, vix_percentile = (run_only(market, v) for v in ranks(market.vix_close))
    iv_rank, iv_percentile = (run_only(market, v) for v in ranks(market.iv_close))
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
    sessions = view.record["sessions_per_year"]
    if sessions is None:
        params = {"reason": "the run has no sessions per year"}
        items[SPREAD] = item(None, 0, ANNUALISED, SPREAD_METHOD, params)
        items[PREMIUM] = item(None, 0, ANNUALISED, PREMIUM_METHOD, params)
        items = with_warm_up(items, market)
        return Output(items=items, tables=tables, figures=drawn(figures))
    found, lagged = premium_items(market, sessions)
    realised = np.sqrt(sessions * open_to_next_open(market) ** 2)[shown]
    iv_open = market.iv_open[shown]
    tables[REALISED] = pa.table(
        {
            "date": days,
            "iv_open": pa.array(known_list(iv_open), pa.float64()),
            "realised": pa.array(known_list(realised), pa.float64()),
            "realised_before": pa.array(known_list(lagged[shown]), pa.float64()),
        }
    )
    figures[REALISED] = realised_figure(
        dates, known_list(iv_open), known_list(realised)
    )
    items = with_warm_up(items | found, market)
    return Output(items=items, tables=tables, figures=drawn(figures))


ITEMS = tuple(MEASURES)
ANALYSIS = Analysis(NAME, ITEMS, (RANK, REALISED), (RANK, REALISED), compute)
