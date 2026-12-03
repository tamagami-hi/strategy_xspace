from dataclasses import dataclass

import numpy as np
import pyarrow as pa
from scipy import stats

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.figures.distribution import interval_distribution
from ssp_worker.figures.fan import fan_chart
from ssp_worker.headline import drawdowns, underwater
from ssp_worker.inputs import InputRefused, View
from ssp_worker.report import item
from ssp_worker.series import trades_of, with_counted

NAME = "montecarlo"
FAN = f"{NAME}_fan"
DRAWDOWN = f"{NAME}_drawdown"
PATHS = 10_000
CHUNK_CELLS = 262_144
FAN_STEPS = 100
BANDS = (5, 25, 50, 75, 95)
QUANTILES = (5, 25, 50, 75, 95, 99)
LEVEL = 0.95
TOTAL_LOSS = 1.0
PAISE_PER_RUPEE = 100.0
RESAMPLED = "resampled"
RESHUFFLED = "reshuffled"
SAMPLINGS = {
    RESAMPLED: "the trades drawn with replacement",
    RESHUFFLED: "the trades in a random order",
}
MEASURES = {
    "max_drawdown": "paise",
    "loss_streak": "count",
    "final_pnl": "paise",
}
ASSUMES = "exchangeable, independent trades"
SPREAD_METHOD = "Monte Carlo over the trade sequence, {}"
RUIN_METHOD = "share of resampled paths whose equity touches capital × (1 − level)"
PROBABILITY = "probability"


@dataclass(frozen=True)
class Paths:
    max_drawdown: np.ndarray
    loss_streak: np.ndarray
    final_pnl: np.ndarray
    lowest: np.ndarray
    steps: np.ndarray
    fan: dict[int, np.ndarray]


def longest_run(losing: np.ndarray) -> np.ndarray:
    rows, size = losing.shape
    framed = np.zeros((rows, size + 2), dtype=np.int8)
    framed[:, 1:-1] = losing
    steps = np.diff(framed, axis=1).ravel()
    start, end = np.flatnonzero(steps == 1), np.flatnonzero(steps == -1)
    best = np.zeros(rows, dtype=np.int64)
    np.maximum.at(best, start // (size + 1), end - start)
    return best


def draw_rows(
    size: int, rows: int, rng: np.random.Generator, replace: bool
) -> np.ndarray:
    if replace:
        return rng.integers(0, size, (rows, size))
    return rng.permuted(np.broadcast_to(np.arange(size), (rows, size)), axis=1)


def simulate(
    nets: np.ndarray, paths: int, rng: np.random.Generator, replace: bool
) -> Paths:
    size = len(nets)
    steps = np.unique(np.linspace(0, size - 1, min(size, FAN_STEPS)).astype(np.int64))
    rows = max(1, CHUNK_CELLS // size)
    deepest, streak, final, lowest, sampled = [], [], [], [], []
    for start in range(0, paths, rows):
        drawn = nets[draw_rows(size, min(rows, paths - start), rng, replace)]
        equity = np.cumsum(drawn, axis=1)
        deepest.append(underwater(equity)[1].max(axis=1))
        streak.append(longest_run(drawn < 0))
        final.append(equity[:, -1].copy())
        lowest.append(equity.min(axis=1))
        sampled.append(equity[:, steps])
    fan = np.percentile(np.concatenate(sampled), BANDS, axis=0)
    return Paths(
        np.concatenate(deepest),
        np.concatenate(streak).astype(np.float64),
        np.concatenate(final),
        np.concatenate(lowest),
        steps + 1,
        dict(zip(BANDS, fan)),
    )


def ruin_level(parameters: dict) -> float:
    level = parameters.get("ruin_level")
    if level is None:
        return TOTAL_LOSS
    if type(level) not in (int, float) or not 0 < level <= 1:
        raise InputRefused(f"job.json: {NAME}'s ruin_level must be above 0, at most 1")
    return float(level)


def ruin_of(lowest: np.ndarray, capital: float, level: float) -> tuple[float, list]:
    ruined = int((lowest <= -level * capital).sum())
    test = stats.binomtest(ruined, len(lowest))
    found = test.proportion_ci(confidence_level=LEVEL, method="exact")
    return ruined / len(lowest), [float(found.low), float(found.high)]


def spread_params(sampling: str) -> dict:
    return {"assumes": ASSUMES, "sampling": SAMPLINGS[sampling]}


def spread_item(values, sampling, measure, size, reps, seed) -> dict:
    low, median, high = np.percentile(values, (5, 50, 95))
    params = spread_params(sampling) | {"paths": reps}
    method = SPREAD_METHOD.format(sampling)
    unit = MEASURES[measure]
    ci = [float(low), float(high)]
    return item(float(median), size, unit, method, params, ci, seed)


def quantile_rows(sampling: str, simulated: Paths) -> list[dict]:
    rows = []
    for measure in MEASURES:
        values = np.percentile(getattr(simulated, measure), QUANTILES)
        for quantile, value in zip(QUANTILES, values):
            rows.append(
                {
                    "sampling": sampling,
                    "measure": measure,
                    "percentile": quantile,
                    "value": float(value),
                }
            )
    return rows


def fan_table(simulated: Paths) -> pa.Table:
    columns = {"trade": simulated.steps.tolist()}
    return pa.table(columns | {f"p{b}": simulated.fan[b].tolist() for b in BANDS})


def figures_of(simulated: Paths, nets: np.ndarray) -> dict:
    rupees = {band: path / PAISE_PER_RUPEE for band, path in simulated.fan.items()}
    deepest = simulated.max_drawdown / PAISE_PER_RUPEE
    seen = float(drawdowns(nets[None, :])[0][0]) / PAISE_PER_RUPEE
    low, high = np.percentile(deepest, (5, 95))
    title = "Equity across resampled trade sequences"
    return {
        FAN: fan_chart(simulated.steps, rupees, title, "trade", "₹"),
        DRAWDOWN: interval_distribution(
            deepest,
            seen,
            [float(low), float(high)],
            "Maximum drawdown across resampled trade sequences",
            "₹",
        ),
    }


def items_of(runs: dict, size: int, reps: int, seed: str) -> dict:
    return {
        key: spread_item(
            getattr(runs[sampling], measure), sampling, measure, size, reps, seed
        )
        for key, (sampling, measure) in SPREADS.items()
    }


def ruin_item(view: View, simulated: Paths, parameters: dict, size, reps, seed) -> dict:
    level = ruin_level(parameters)
    capital = view.record["capital_paise"]
    params = {"paths": reps, "ruin_level": level, "assumes": ASSUMES}
    if capital is None:
        return item(None, size, PROBABILITY, RUIN_METHOD, params, needs="capital")
    share, ci = ruin_of(simulated.lowest, capital, level)
    return item(share, size, PROBABILITY, RUIN_METHOD, params, ci, seed)


def unknown_items(reason: str, size: int, level: float) -> dict:
    said = {"reason": reason}
    found = {
        key: item(
            None,
            size,
            MEASURES[measure],
            SPREAD_METHOD.format(sampling),
            spread_params(sampling) | said,
        )
        for key, (sampling, measure) in SPREADS.items()
    }
    params = {"ruin_level": level, "assumes": ASSUMES} | said
    return found | {RUIN: item(None, size, PROBABILITY, RUIN_METHOD, params)}


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters, NAME, PATHS)
    level = ruin_level(parameters)
    trades = trades_of(view)
    size = len(trades.net)
    if size == 0:
        items = unknown_items("no trades", 0, level)
        return Output(items=with_counted(items, trades.counted))
    if not trades.known:
        items = unknown_items("a trade of unknown P&L", size, level)
        return Output(items=with_counted(items, trades.counted))
    runs = {
        RESAMPLED: simulate(trades.net, reps, seeded.rng, True),
        RESHUFFLED: simulate(trades.net, reps, seeded.rng, False),
    }
    items = items_of(runs, size, reps, seeded.seed)
    items[RUIN] = ruin_item(view, runs[RESAMPLED], parameters, size, reps, seeded.seed)
    rows = [
        row for sampling, run in runs.items() for row in quantile_rows(sampling, run)
    ]
    return Output(
        items=with_counted(items, trades.counted),
        tables={NAME: pa.Table.from_pylist(rows), FAN: fan_table(runs[RESAMPLED])},
        figures=figures_of(runs[RESAMPLED], trades.net),
    )


RUIN = f"{NAME}.ruin"
SPREADS = {
    f"{NAME}.{sampling}.{measure}": (sampling, measure)
    for sampling in SAMPLINGS
    for measure in MEASURES
    if (sampling, measure) != (RESHUFFLED, "final_pnl")
}
ITEMS = (*SPREADS, RUIN)
ANALYSIS = Analysis(NAME, ITEMS, (NAME, FAN), (FAN, DRAWDOWN), compute)
