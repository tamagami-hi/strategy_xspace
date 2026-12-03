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
SAMPLING = "the trades drawn with replacement"
SPREAD = "the 5th to the 95th percentile across the paths, a 90% range"
RUIN_INTERVAL = (
    "Clopper–Pearson 95% interval of the simulated share: the Monte Carlo error "
    "of so many paths, not the uncertainty of ruin itself"
)
MEASURES = {
    "max_drawdown": "paise",
    "loss_streak": "count",
    "final_pnl": "paise",
}
ASSUMES = "exchangeable, independent trades"
SPREAD_METHOD = f"Monte Carlo over the trade sequence, {RESAMPLED}"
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


def simulate(nets: np.ndarray, paths: int, rng: np.random.Generator) -> Paths:
    size = len(nets)
    steps = np.unique(np.linspace(0, size - 1, min(size, FAN_STEPS)).astype(np.int64))
    rows = max(1, CHUNK_CELLS // size)
    deepest, streak, final, lowest, sampled = [], [], [], [], []
    for start in range(0, paths, rows):
        drawn = nets[rng.integers(0, size, (min(rows, paths - start), size))]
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


def spread_params() -> dict:
    return {"assumes": ASSUMES, "sampling": SAMPLING, "interval": SPREAD}


def spread_item(values, measure, size, reps, seed) -> dict:
    low, median, high = np.percentile(values, (5, 50, 95))
    params = spread_params() | {"paths": reps}
    unit = MEASURES[measure]
    ci = [float(low), float(high)]
    return item(float(median), size, unit, SPREAD_METHOD, params, ci, seed)


def quantile_rows(simulated: Paths) -> list[dict]:
    rows = []
    for measure in MEASURES:
        values = np.percentile(getattr(simulated, measure), QUANTILES)
        for quantile, value in zip(QUANTILES, values):
            rows.append(
                {
                    "sampling": RESAMPLED,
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


def items_of(simulated: Paths, size: int, reps: int, seed: str) -> dict:
    return {
        key: spread_item(getattr(simulated, measure), measure, size, reps, seed)
        for key, measure in SPREADS.items()
    }


def ruin_item(view: View, simulated: Paths, parameters: dict, size, reps, seed) -> dict:
    level = ruin_level(parameters)
    capital = view.record["capital_paise"]
    params = {"paths": reps, "ruin_level": level, "assumes": ASSUMES}
    params |= {"interval": RUIN_INTERVAL}
    if capital is None:
        return item(None, size, PROBABILITY, RUIN_METHOD, params, needs="capital")
    share, ci = ruin_of(simulated.lowest, capital, level)
    return item(share, size, PROBABILITY, RUIN_METHOD, params, ci, seed)


def unknown_items(reason: str, size: int, level: float) -> dict:
    said = {"reason": reason}
    found = {
        key: item(None, size, MEASURES[measure], SPREAD_METHOD, spread_params() | said)
        for key, measure in SPREADS.items()
    }
    params = {"ruin_level": level, "assumes": ASSUMES, "interval": RUIN_INTERVAL}
    params |= said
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
    simulated = simulate(trades.net, reps, seeded.rng)
    items = items_of(simulated, size, reps, seeded.seed)
    items[RUIN] = ruin_item(view, simulated, parameters, size, reps, seeded.seed)
    rows = quantile_rows(simulated)
    return Output(
        items=with_counted(items, trades.counted),
        tables={NAME: pa.Table.from_pylist(rows), FAN: fan_table(simulated)},
        figures=figures_of(simulated, trades.net),
    )


RUIN = f"{NAME}.ruin"
SPREADS = {f"{NAME}.{RESAMPLED}.{measure}": measure for measure in MEASURES}
ITEMS = (*SPREADS, RUIN)
ANALYSIS = Analysis(NAME, ITEMS, (NAME, FAN), (FAN, DRAWDOWN), compute)
