import math
from bisect import bisect_left

import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.bars import bars
from ssp_worker.figures.lines import lines
from ssp_worker.headline import drawdowns
from ssp_worker.inputs import View
from ssp_worker.plain_words import bucket_words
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
from ssp_worker.trading_clock import ist_date
from ssp_worker.volatility import (
    FEWEST_HISTORY,
    REFIT_SESSIONS,
    causal_terciles,
    expanding_mean_before,
    forecast_variance,
    market_returns,
)

NAME = "conditioning"
TERCILES = f"{NAME}_terciles"
TARGET = f"{NAME}_target"
LABELS = ("low", "mid", "high")
FORECAST_RULE = (
    "the underlying's GARCH(1,1) forecast for the day, from returns before it, "
    f"refitted every {REFIT_SESSIONS} sessions"
)
TERCILE_METHOD = f"mean daily net P&L by the tercile of {FORECAST_RULE}"
CAP = 2.0
ROUNDING = (
    "rounded half up to whole lots of the day's lot step, the greatest common "
    "divisor of the lots of the legs held that day, each read from its own entry "
    "fill, so each leg's lots stay whole and in ratio"
)
TARGET_METHOD = (
    "net P&L had each day's size been the mean forecast before it over the day's "
    "forecast, capped at twice the run's size and " + ROUNDING + "; the day's net "
    "P&L is scaled whole, so its charges scale linearly with the lots too"
)
NO_FILLS = "the run's fills, which give each leg's lots, were not read"
NO_LOTS = (
    "a day of P&L with no leg held whose entry fill gives its lots, or a held "
    "leg's entry fill missing from the run's fills"
)
RAW_METHOD = "net P&L of the same days at the run's own size"
NO_HISTORY = f"fewer than {FEWEST_HISTORY} forecasts before any day"
UNKNOWN_DAY = "a day of unknown P&L"
BOUNDARY = (
    f"nearest-rank terciles of the forecasts before the day, at least {FEWEST_HISTORY}"
)


def forecast_by_day(market: Market) -> dict:
    returns = market_returns(market)
    variance = forecast_variance(returns)
    return dict(zip(returns.dates, np.sqrt(variance)))


def scaled_sizes(forecasts: np.ndarray) -> np.ndarray:
    return expanding_mean_before(forecasts) / forecasts


def whole_lots(wanted: float, step: int) -> int:
    return math.floor(min(wanted, CAP) * step + 0.5)


def held_days(leg: dict, dates: list) -> list:
    last = dates[-1] if leg["exit_ts"] is None else ist_date(leg["exit_ts"])
    return dates[bisect_left(dates, leg["entry_date"]) : bisect_left(dates, last) + 1]


def lots_by_fill(view: View) -> dict:
    fills = view.fills
    return dict(
        zip(fills.column("fill_id").to_pylist(), fills.column("lots").to_pylist())
    )


def lot_steps(view: View, dates: list) -> dict | None:
    if view.fills is None:
        return None
    if not dates:
        return {}
    lots = lots_by_fill(view)
    steps, unread = {}, set()
    for leg in view.trades.to_pylist():
        found = lots.get(leg["entry_fill_id"])
        for day in held_days(leg, dates):
            if found is None:
                unread.add(day)
            else:
                steps[day] = math.gcd(steps.get(day, 0), found)
    return {day: step for day, step in steps.items() if day not in unread}


def sized_rows(dates: list, raw: np.ndarray, wanted: np.ndarray, steps: dict):
    rows = []
    for day, net, size in zip(dates, raw.tolist(), wanted.tolist()):
        step = steps.get(day)
        if step is None:
            if net != 0:
                return None
            rows.append((day, size, None, None, None, 0.0))
            continue
        lots = whole_lots(size, step)
        rows.append((day, size, step, lots, lots / step, net * lots / step))
    return rows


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
    return Output(items=no_pnl_items(size, {}, NEEDS_MARKET))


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


def unsized(count: int, reason: str, raw: dict | None = None):
    params = {"reason": reason}
    return (
        raw or item(None, count, "paise", RAW_METHOD, params),
        item(None, count, "paise", TARGET_METHOD, params),
        {},
        {},
    )


def target_table(rows: list, forecast: np.ndarray, raw: np.ndarray) -> pa.Table:
    day, wanted, step, lots, size, targeted = (list(found) for found in zip(*rows))
    return pa.table(
        {
            "date": day,
            "forecast": forecast.tolist(),
            "wanted_size": wanted,
            "lot_step": pa.array(step, pa.int32()),
            "lots": pa.array(lots, pa.int32()),
            "size": pa.array(size, pa.float64()),
            "raw": raw.tolist(),
            "targeted": targeted,
        }
    )


def targeted_params(rows: list, targeted: np.ndarray) -> dict:
    sizes = [row[4] for row in rows if row[4] is not None]
    return {
        "max_drawdown": deepest(targeted),
        "mean_size": float(np.mean(sizes)) if sizes else None,
        "cap": CAP,
        "capped_days": sum(1 for row in rows if row[1] > CAP),
        "rounding": ROUNDING,
        "no_lot_days": sum(1 for row in rows if row[3] == 0),
    }


def target_outputs(days: Days, forecast: np.ndarray, sizes: np.ndarray, steps):
    sized = np.isfinite(sizes)
    count = int(sized.sum())
    if count == 0:
        return unsized(0, NO_HISTORY)
    raw = days.net[sized]
    raw_item = item(
        float(raw.sum()), count, "paise", RAW_METHOD, {"max_drawdown": deepest(raw)}
    )
    if steps is None:
        return unsized(count, NO_FILLS, raw_item)
    dates = [day for day, kept in zip(days.dates, sized) if kept]
    rows = sized_rows(dates, raw, sizes[sized], steps)
    if rows is None:
        return unsized(count, NO_LOTS, raw_item)
    targeted = np.array([row[5] for row in rows], dtype=np.float64)
    figure = lines(
        [day.isoformat() for day in dates],
        {
            "as run": (np.cumsum(raw) / PAISE_PER_RUPEE).tolist(),
            "sized by the forecast": (np.cumsum(targeted) / PAISE_PER_RUPEE).tolist(),
        },
        "The profit as run, and with each day sized by the forecast",
        "trading day",
        "₹",
    )
    return (
        raw_item,
        item(
            float(targeted.sum()),
            count,
            "paise",
            TARGET_METHOD,
            targeted_params(rows, targeted),
        ),
        {TARGET: target_table(rows, forecast[sized], raw)},
        {TARGET: figure},
    )


def pnl_outputs(days: Days, market: Market, steps: dict | None):
    by_day = forecast_by_day(market)
    history = np.array([by_day.get(day, np.nan) for day in market.dates])
    labels_of = dict(zip(market.dates, causal_terciles(history)))
    sizes_of = dict(zip(market.dates, scaled_sizes(history)))
    labels = [labels_of.get(day) for day in days.dates]
    forecast = np.array([by_day.get(day, np.nan) for day in days.dates])
    sizes = np.array([sizes_of.get(day, np.nan) for day in days.dates])
    rows = tercile_rows(days, labels)
    raw, targeted, tables, figures = target_outputs(days, forecast, sizes, steps)
    items = tercile_items(rows) | {RAW: raw, TARGETED: targeted}
    if any(row["days"] for row in rows):
        tables = tables | {TERCILES: pa.Table.from_pylist(rows)}
        figures = figures | {
            TERCILES: bars(
                [bucket_words("tercile", row["label"]) for row in rows],
                [(row["mean_net_pnl"] or 0.0) / PAISE_PER_RUPEE for row in rows],
                "The average day by how much movement was forecast",
                "movement forecast from the days before",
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
    if not days.known:
        items = no_pnl_items(size, {"reason": UNKNOWN_DAY})
        return Output(items=with_warm_up(items, market))
    steps = lot_steps(view, list(days.dates))
    found, tables, figures = pnl_outputs(days, market, steps)
    return Output(items=with_warm_up(found, market), tables=tables, figures=figures)


RAW = f"{NAME}.raw"
TARGETED = f"{NAME}.targeted"
ITEMS = tuple(f"{NAME}.{label}" for label in LABELS) + (RAW, TARGETED)
ANALYSIS = Analysis(NAME, ITEMS, (TERCILES, TARGET), (TERCILES, TARGET), compute)
