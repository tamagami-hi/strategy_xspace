import numpy as np
import pyarrow as pa
from arch.bootstrap import StationaryBootstrap, optimal_block_length
from scipy import stats

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.figures.distribution import interval_distribution
from ssp_worker.headline import Frame, frame_of, measures, observed
from ssp_worker.inputs import View
from ssp_worker.report import explained, item
from ssp_worker.series import with_counted

NAME = "bootstrap"
REPS = 10_000
CHUNK = 500
SIZE = 0.95
FEWEST_DAYS = 11
PAISE = "paise"
ANNUALISED = "annualised"
METHOD = "stationary bootstrap of the session days, Politis–White block length"
SCENARIO = "a scenario distribution, not a confidence interval of a parameter"
METRICS = {
    "gross_pnl": PAISE,
    "net_pnl": PAISE,
    "trades": "count",
    "days_traded": "count",
    "pi": "ratio",
    "win_rate": "ratio",
    "avg_win": PAISE,
    "avg_loss": PAISE,
    "profit_factor": "ratio",
    "expectancy_trade": PAISE,
    "best_day": PAISE,
    "worst_day": PAISE,
    "es_95": PAISE,
    "max_drawdown": PAISE,
    "max_drawdown_trading_days": "count",
    "sharpe": ANNUALISED,
    "sortino": ANNUALISED,
    "calmar": "ratio",
    "psr_0": "ratio",
    "min_trl": "days",
}
UNDEFINED = {
    "win_rate": "no trades",
    "expectancy_trade": "no trades",
    "avg_win": "no winning trade",
    "avg_loss": "no losing trade",
    "profit_factor": "no losing trade",
    "calmar": "no drawdown",
    "sortino": "no day below the risk-free rate",
    "min_trl": "the Sharpe ratio is not above zero",
}
OTHERWISE = "undefined on these days"
UNKNOWN_DAY = "a day of unknown P&L"
UNKNOWN_TRADE = "a trade of unknown P&L"
UNKNOWN_GROSS = "a day of unknown gross P&L"
NET, GROSS = "net", "gross"
FROM_GROSS = "block length from the daily gross P&L: a day's net P&L is unknown"
ONE_VALUE = "every resample gives the same value"
NO_VALUE = "no resample has a value"
BY_TRADE = {"win_rate", "avg_win", "avg_loss", "profit_factor", "expectancy_trade"}
COUNTED = BY_TRADE | {"trades"}
NEEDS_CAPITAL = {"sharpe", "sortino", "psr_0", "min_trl"}
SCENARIOS = {"max_drawdown", "max_drawdown_trading_days"}
DRAWN = {
    "net_pnl": ("Net P&L across resamples", "₹", 100.0),
    "max_drawdown": ("Maximum drawdown across resamples", "₹", 100.0),
    "sharpe": ("Sharpe ratio across resamples", "annualised", 1.0),
    "calmar": ("Calmar ratio across resamples", "ratio", 1.0),
}


def basis_of(frame: Frame) -> tuple[str, np.ndarray]:
    return (GROSS, frame.gross) if np.isnan(frame.net).any() else (NET, frame.net)


def why_no_block(basis: str, series: np.ndarray) -> str | None:
    if np.isnan(series).any():
        return f"no block length: {UNKNOWN_GROSS}"
    if len(series) < FEWEST_DAYS:
        return f"fewer than {FEWEST_DAYS} days: {len(series)}"
    return f"the daily {basis} P&L does not vary" if np.ptp(series) == 0 else None


def block_length(series: np.ndarray) -> float:
    found = float(optimal_block_length(series)["stationary"].iloc[0])
    return max(found, 1.0)


def replicates(
    frame: Frame, block: float, reps: int, rng: np.random.Generator
) -> dict[str, np.ndarray]:
    sampler = StationaryBootstrap(block, np.arange(len(frame.net)), seed=rng)
    chunks, rows = [], []
    for (index,), _ in sampler.bootstrap(reps):
        rows.append(index)
        if len(rows) == CHUNK:
            chunks.append(measures(frame, np.stack(rows)))
            rows = []
    if rows:
        chunks.append(measures(frame, np.stack(rows)))
    return {name: np.concatenate([c[name] for c in chunks]) for name in chunks[0]}


def leave_one_out(frame: Frame) -> dict[str, np.ndarray]:
    size = len(frame.net)
    days = np.arange(size)
    return measures(frame, np.stack([np.delete(days, day) for day in days]))


def acceleration(jackknife: np.ndarray) -> float | None:
    if not np.isfinite(jackknife).all():
        return None
    gaps = jackknife.mean() - jackknife
    numerator = float((gaps**3).sum())
    denominator = 6 * float((gaps**2).sum()) ** 1.5
    if denominator <= abs(numerator) * np.finfo(np.float64).eps:
        return None
    return numerator / denominator


def interval(
    values: np.ndarray, base: float, jackknife: np.ndarray
) -> tuple[list[float] | None, str | None, int]:
    finite = values[np.isfinite(values)]
    if not np.isfinite(base) or len(finite) == 0 or np.ptp(finite) == 0:
        return None, None, len(finite)
    tail = (1 - SIZE) / 2
    levels = np.array([tail, 1 - tail])
    share = float((finite < base).mean())
    accelerated = acceleration(jackknife)
    method = "percentile"
    if 0 < share < 1 and accelerated is not None:
        bias = stats.norm.ppf(share)
        normal = stats.norm.ppf(levels)
        levels = stats.norm.cdf(
            bias + (bias + normal) / (1 - accelerated * (bias + normal))
        )
        method = "bca"
    low, high = np.percentile(finite, 100 * levels)
    return [float(low), float(high)], method, len(finite)


def unit_of(metric: str, pi: float) -> str:
    unit = METRICS[metric]
    return f"{unit}, π = {pi:.2f}" if unit == ANNUALISED else unit


def needs_of(metric: str, frame: Frame) -> str | None:
    return "capital" if metric in NEEDS_CAPITAL and frame.excess is None else None


def sample_of(metric: str, found: dict) -> int:
    return int(found["trades"]) if metric in BY_TRADE else int(found["days_total"])


def label_of(frame: Frame) -> dict:
    if frame.excess is None or frame.deducted:
        return {}
    return {"label": "Sharpe of P&L: no risk-free rate deducted"}


def why_none(metric: str, frame: Frame, found: dict, params: dict) -> dict:
    if needs_of(metric, frame) is not None:
        return params
    return explained(params, found[metric], UNDEFINED.get(metric, OTHERWISE))


def why_unread(metric: str, frame: Frame, found: dict) -> str | None:
    if np.isfinite(found[metric]):
        return None
    if metric in BY_TRADE:
        return UNKNOWN_TRADE if np.isnan(frame.wins).any() else None
    if metric == "gross_pnl":
        return UNKNOWN_GROSS
    return UNKNOWN_DAY if np.isnan(frame.net).any() else None


def bare_item(metric: str, frame: Frame, found: dict, reason: str) -> dict:
    needs = needs_of(metric, frame)
    return item(
        found[metric],
        sample_of(metric, found),
        unit_of(metric, found["pi"]),
        METHOD,
        params={"reason": reason} if needs is None else {},
        needs=needs,
    )


def why_bare(metric: str, frame: Frame, found: dict, reason: str) -> str:
    if np.isfinite(found[metric]):
        return reason
    unread = why_unread(metric, frame, found)
    return unread or UNDEFINED.get(metric, OTHERWISE)


def bare_items(frame: Frame, found: dict, reason: str) -> dict:
    return {
        f"{NAME}.{metric}": bare_item(
            metric, frame, found, why_bare(metric, frame, found, reason)
        )
        for metric in METRICS
    }


def rupees_of(metric: str, values: np.ndarray, seen: float, ci: list[float]):
    scale = DRAWN[metric][2]
    return values / scale, seen / scale, [bound / scale for bound in ci]


def figure_of(metric: str, values: np.ndarray, seen: float, ci: list[float]):
    drawn, base, bounds = rupees_of(metric, values[np.isfinite(values)], seen, ci)
    title, axis, _ = DRAWN[metric]
    return interval_distribution(drawn, base, bounds, title, axis)


def table_of(rows: list[dict]) -> pa.Table:
    schema = pa.schema(
        [
            ("metric", pa.string()),
            ("value", pa.float64()),
            ("low", pa.float64()),
            ("high", pa.float64()),
            ("interval", pa.string()),
            ("replicates", pa.int64()),
        ]
    )
    return pa.Table.from_pylist(rows, schema=schema)


def row_of(metric: str, value: float, ci, method: str | None, defined: int) -> dict:
    low, high = ci or (None, None)
    return {
        "metric": metric,
        "value": value if np.isfinite(value) else None,
        "low": low,
        "high": high,
        "interval": method,
        "replicates": defined,
    }


def reading_of(metric: str, basis: str) -> dict:
    if metric in SCENARIOS:
        return {"reading": SCENARIO}
    return {"reading": FROM_GROSS} if basis == GROSS else {}


def interval_item(metric: str, frame: Frame, found: dict, ci, params, seed) -> dict:
    if ci is None and np.isfinite(found[metric]):
        params = params | {"reason": ONE_VALUE if params["replicates"] else NO_VALUE}
    return item(
        found[metric],
        sample_of(metric, found),
        unit_of(metric, found["pi"]),
        METHOD,
        params=why_none(metric, frame, found, params),
        ci=ci,
        seed=seed,
        needs=needs_of(metric, frame),
    )


def intervals(
    frame: Frame, found: dict, basis: str, block: float, seeded: Seeded, reps: int
):
    drawn = replicates(frame, block, reps, seeded.rng)
    jackknife = leave_one_out(frame)
    items, rows, figures = {}, [], {}
    for metric in METRICS:
        unread = why_unread(metric, frame, found)
        if unread is not None:
            items[f"{NAME}.{metric}"] = bare_item(metric, frame, found, unread)
            rows.append(row_of(metric, found[metric], None, None, 0))
            continue
        ci, method, defined = interval(drawn[metric], found[metric], jackknife[metric])
        params = {"block": block, "reps": reps, "replicates": defined}
        params |= {"interval": method} | label_of(frame) | reading_of(metric, basis)
        items[f"{NAME}.{metric}"] = interval_item(
            metric, frame, found, ci, params, seeded.seed
        )
        rows.append(row_of(metric, found[metric], ci, method, defined))
        if metric in DRAWN and ci is not None:
            figures[f"{NAME}_{metric}"] = figure_of(
                metric, drawn[metric], found[metric], ci
            )
    return items, rows, figures


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters, NAME, REPS)
    frame = frame_of(view)
    found = observed(frame) if len(frame.net) else None
    if found is None:
        return Output(items={})
    basis, series = basis_of(frame)
    reason = why_no_block(basis, series)
    if reason is not None:
        return Output(items=counted_of(bare_items(frame, found, reason), frame))
    block = block_length(series)
    items, rows, figures = intervals(frame, found, basis, block, seeded, reps)
    items = counted_of(items, frame)
    return Output(items=items, tables={NAME: table_of(rows)}, figures=figures)


def counted_of(items: dict, frame: Frame) -> dict:
    keys = {f"{NAME}.{metric}" for metric in COUNTED}
    by_trade = {key: found for key, found in items.items() if key in keys}
    return items | with_counted(by_trade, frame.counted)


ANALYSIS = Analysis(
    NAME,
    tuple(f"{NAME}.{metric}" for metric in METRICS),
    (NAME,),
    tuple(f"{NAME}_{metric}" for metric in DRAWN),
    compute,
)
