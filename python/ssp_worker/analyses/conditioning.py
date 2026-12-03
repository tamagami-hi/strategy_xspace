import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.bars import bars
from ssp_worker.figures.lines import lines
from ssp_worker.headline import drawdowns
from ssp_worker.inputs import View
from ssp_worker.report import explained, item
from ssp_worker.series import (
    NEEDS_MARKET,
    PAISE_PER_RUPEE,
    Days,
    Market,
    days_of,
    market_of,
    with_warm_up,
)
from ssp_worker.volatility import (
    FEWEST_HISTORY,
    PERCENT,
    REFIT_SESSIONS,
    causal_terciles,
    expanding_mean_before,
    forecast_variance,
    har_forecast,
    market_returns,
)

NAME = "conditioning"
TERCILES = f"{NAME}_terciles"
TARGET = f"{NAME}_target"
HAR = f"{NAME}_har"
LABELS = ("low", "mid", "high")
FORECAST_RULE = (
    "the underlying's GARCH(1,1) forecast for the day, from returns before it, "
    f"refitted every {REFIT_SESSIONS} sessions"
)
TERCILE_METHOD = f"mean daily net P&L by the tercile of {FORECAST_RULE}"
TARGET_METHOD = (
    "net P&L had each day's size been the mean forecast before it over the day's "
    "forecast, with no cap and no rounding to lots"
)
RAW_METHOD = "net P&L of the same days at the run's own size"
HAR_METHOD = "correlation of the HAR-RV forecast with the day's realised variance"
NO_HISTORY = f"fewer than {FEWEST_HISTORY} forecasts before any day"
FLAT_REALISED = "the realised variance does not vary"
FLAT_FORECAST = "the forecast does not vary"
UNKNOWN_DAY = "a day of unknown P&L"
BOUNDARY = (
    f"nearest-rank terciles of the forecasts before the day, at least {FEWEST_HISTORY}"
)


def forecast_by_day(market: Market) -> dict:
    returns = market_returns(market)
    variance = forecast_variance(returns, "garch").variance
    return dict(zip(returns.dates, np.sqrt(variance)))


def scaled_sizes(forecasts: np.ndarray) -> np.ndarray:
    return expanding_mean_before(forecasts) / forecasts


def tercile_rows(days: Days, labels: list) -> list[dict]:
    rows = []
    for label in LABELS:
        chosen = np.array([found == label for found in labels], dtype=bool)
        nets = days.net[chosen]
        rows.append(
            {
                "label": label,
                "days": int(chosen.sum()),
                "active_days": int(days.traded[chosen].sum()),
                "net_pnl": float(nets.sum()),
                "mean_net_pnl": float(nets.mean()) if len(nets) else None,
            }
        )
    return rows


def deepest(values: np.ndarray) -> float:
    return float(drawdowns(values[None, :])[0][0])


def harness(market: Market, sessions: float | None):
    forecast = har_forecast(market.realised_var)
    known = np.isfinite(forecast) & np.isfinite(market.realised_var)
    known &= market.reported(market.dates)
    if known.sum() < 3:
        return None
    scale = 1.0 if sessions is None else sessions
    found = forecast[known]
    seen = market.realised_var[known]
    return {
        "dates": [day for day, kept in zip(market.dates, known) if kept],
        "forecast": PERCENT * np.sqrt(found * scale),
        "realised": PERCENT * np.sqrt(seen * scale),
        "correlation": float(np.corrcoef(found, seen)[0, 1]),
        "n": int(known.sum()),
    }


def why_flat(forecast: np.ndarray, realised: np.ndarray) -> str:
    return FLAT_REALISED if np.ptp(realised) == 0 else FLAT_FORECAST


def har_outputs(found: dict | None, sessions: float | None):
    if found is None:
        reason = "too few days of known realised variance"
        params = {"reason": reason}
        return item(None, 0, "correlation", HAR_METHOD, params), {}, {}
    convention = "√(A × variance)" if sessions is not None else "√variance, a day"
    params = {"annualised": convention, "refit_sessions": REFIT_SESSIONS}
    series = {"forecast": found["forecast"], "realised": found["realised"]}
    params = explained(params, found["correlation"], why_flat(**series))
    table = {"date": found["dates"]}
    table |= {name: values.tolist() for name, values in series.items()}
    figure = lines(
        [day.isoformat() for day in found["dates"]],
        {name: values.tolist() for name, values in series.items()},
        "HAR-RV forecast against the day's realised volatility",
        "session",
        "%",
    )
    return (
        item(found["correlation"], found["n"], "correlation", HAR_METHOD, params),
        {HAR: pa.table(table)},
        {HAR: figure},
    )


def no_pnl_items(size: int, params: dict, needs: str | None = None) -> dict:
    items = {
        f"{NAME}.{label}": item(
            None, size, "paise per day", TERCILE_METHOD, params, needs=needs
        )
        for label in LABELS
    }
    return items | {
        RAW: item(None, size, "paise", RAW_METHOD, params, needs=needs),
        TARGETED: item(None, size, "paise", TARGET_METHOD, params, needs=needs),
    }


def needs_market(size: int) -> Output:
    har = item(None, 0, "correlation", HAR_METHOD, needs=NEEDS_MARKET)
    items = no_pnl_items(size, {}, NEEDS_MARKET) | {HAR_ITEM: har}
    return Output(items=items)


def tercile_items(rows: list[dict]) -> dict:
    labelled = any(row["days"] for row in rows)
    return {
        f"{NAME}.{row['label']}": item(
            row["mean_net_pnl"],
            row["days"],
            "paise per day",
            TERCILE_METHOD,
            explained(
                {"active_days": row["active_days"], "boundaries": BOUNDARY},
                row["mean_net_pnl"],
                f"no day in the {row['label']} tercile" if labelled else NO_HISTORY,
            ),
        )
        for row in rows
    }


def target_outputs(days: Days, forecast: np.ndarray, sizes: np.ndarray):
    sized = np.isfinite(sizes)
    count = int(sized.sum())
    if count == 0:
        params = {"reason": NO_HISTORY}
        return (
            item(None, 0, "paise", RAW_METHOD, params),
            item(None, 0, "paise", TARGET_METHOD, params),
            {},
            {},
        )
    raw = days.net[sized]
    targeted = raw * sizes[sized]
    dates = [day for day, kept in zip(days.dates, sized) if kept]
    table = pa.table(
        {
            "date": dates,
            "forecast": forecast[sized].tolist(),
            "size": sizes[sized].tolist(),
            "raw": raw.tolist(),
            "targeted": targeted.tolist(),
        }
    )
    figure = lines(
        [day.isoformat() for day in dates],
        {
            "as run": (np.cumsum(raw) / PAISE_PER_RUPEE).tolist(),
            "volatility-targeted": (np.cumsum(targeted) / PAISE_PER_RUPEE).tolist(),
        },
        "Equity as run and at a volatility-targeted size",
        "session",
        "₹",
    )
    return (
        item(
            float(raw.sum()),
            count,
            "paise",
            RAW_METHOD,
            {"max_drawdown": deepest(raw)},
        ),
        item(
            float(targeted.sum()),
            count,
            "paise",
            TARGET_METHOD,
            {
                "max_drawdown": deepest(targeted),
                "mean_size": float(sizes[sized].mean()),
            },
        ),
        {TARGET: table},
        {TARGET: figure},
    )


def pnl_outputs(days: Days, market: Market):
    by_day = forecast_by_day(market)
    history = np.array([by_day.get(day, np.nan) for day in market.dates])
    labels_of = dict(zip(market.dates, causal_terciles(history)))
    sizes_of = dict(zip(market.dates, scaled_sizes(history)))
    labels = [labels_of.get(day) for day in days.dates]
    forecast = np.array([by_day.get(day, np.nan) for day in days.dates])
    sizes = np.array([sizes_of.get(day, np.nan) for day in days.dates])
    rows = tercile_rows(days, labels)
    raw, targeted, tables, figures = target_outputs(days, forecast, sizes)
    items = tercile_items(rows) | {RAW: raw, TARGETED: targeted}
    if any(row["days"] for row in rows):
        tables = tables | {TERCILES: pa.Table.from_pylist(rows)}
        figures = figures | {
            TERCILES: bars(
                [row["label"] for row in rows],
                [(row["mean_net_pnl"] or 0.0) / PAISE_PER_RUPEE for row in rows],
                "Mean daily net P&L by forecast volatility",
                "forecast volatility tercile",
                "₹ per day",
                [f"{row['days']} days" for row in rows],
            )
        }
    return items, tables, figures


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days = days_of(view)
    size = len(days.net)
    market = market_of(view)
    if market is None:
        return needs_market(size)
    sessions = view.record["sessions_per_year"]
    har, tables, figures = har_outputs(harness(market, sessions), sessions)
    items = {HAR_ITEM: har}
    if not days.known:
        items |= no_pnl_items(size, {"reason": UNKNOWN_DAY})
        return Output(items=with_warm_up(items, market), tables=tables, figures=figures)
    found, pnl_tables, pnl_figures = pnl_outputs(days, market)
    return Output(
        items=with_warm_up(items | found, market),
        tables=tables | pnl_tables,
        figures=figures | pnl_figures,
    )


RAW = f"{NAME}.raw"
TARGETED = f"{NAME}.targeted"
HAR_ITEM = f"{NAME}.har"
ITEMS = tuple(f"{NAME}.{label}" for label in LABELS) + (RAW, TARGETED, HAR_ITEM)
ANALYSIS = Analysis(
    NAME, ITEMS, (TERCILES, TARGET, HAR), (TERCILES, TARGET, HAR), compute
)
