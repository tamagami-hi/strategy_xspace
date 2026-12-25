from dataclasses import dataclass

import numpy as np
import pyarrow as pa
from arch.bootstrap import optimal_block_length
from scipy import stats

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.figures.distribution import interval_distribution
from ssp_worker.figures.fan import fan_chart
from ssp_worker.headline import drawdowns, underwater
from ssp_worker.inputs import InputRefused, View
from ssp_worker.report import item
from ssp_worker.series import PAISE_PER_RUPEE, Days, days_of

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
FEWEST_DAYS = 11
SAMPLED = "days"
SAMPLING = (
    "whole days drawn in stationary blocks of sessions, Politis–White mean block "
    "length, so a run of losing days stays together"
)
SPREAD = "the 5th to the 95th percentile across the paths, a 90% range"
RUIN_INTERVAL = (
    "Clopper–Pearson 95% interval of the simulated share: the Monte Carlo error "
    "of so many paths, not the uncertainty of ruin itself"
)
MEASURES = {
    "max_drawdown": "paise",
    "loss_streak": "days",
    "final_pnl": "paise",
}
PROFIT = "final_pnl"
PROFIT_READING = (
    "the middle of the simulated paths; their spread, the 5th to the 95th percentile, "
    "is what the same days could have made, not the likely range of the net profit"
)
ASSUMES = "days depend on one another no further than about a block"
SPREAD_METHOD = "Monte Carlo over the daily net P&L, a stationary block bootstrap"
RUIN_METHOD = "share of the paths of days whose equity touches capital × (1 − level)"
PROBABILITY = "probability"
UNKNOWN_DAY = "a day of unknown P&L"
FLAT = "the days do not vary"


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


def block_index(size: int, block: float, rows: int, rng) -> np.ndarray:
    starts = rng.integers(0, size, (rows, size))
    fresh = rng.random((rows, size)) < 1.0 / block
    fresh[:, 0] = True
    steps = np.arange(size)
    began = np.maximum.accumulate(np.where(fresh, steps, 0), axis=1)
    first = np.take_along_axis(starts, began, axis=1)
    return (first + steps - began) % size


def block_length(nets: np.ndarray) -> float:
    found = float(optimal_block_length(nets)["stationary"].iloc[0])
    return max(found, 1.0)


def simulate(nets: np.ndarray, block: float, paths: int, rng) -> Paths:
    size = len(nets)
    steps = np.unique(np.linspace(0, size - 1, min(size, FAN_STEPS)).astype(np.int64))
    rows = max(1, CHUNK_CELLS // size)
    deepest, streak, final, lowest, sampled = [], [], [], [], []
    for start in range(0, paths, rows):
        drawn = nets[block_index(size, block, min(rows, paths - start), rng)]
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


def spread_params(measure: str) -> dict:
    said = {"assumes": ASSUMES, "sampling": SAMPLING}
    if measure == PROFIT:
        return said | {"reading": PROFIT_READING}
    return said | {"interval": SPREAD}


def spread_item(values, measure, size, params, seed) -> dict:
    low, median, high = np.percentile(values, (5, 50, 95))
    spread = [float(low), float(high)]
    said = spread_params(measure) | params
    if measure == PROFIT:
        said |= {"spread_of_paths": spread}
    ci = None if measure == PROFIT else spread
    unit = MEASURES[measure]
    return item(float(median), size, unit, SPREAD_METHOD, said, ci, seed)


def quantile_rows(simulated: Paths) -> list[dict]:
    rows = []
    for measure in MEASURES:
        values = np.percentile(getattr(simulated, measure), QUANTILES)
        for quantile, value in zip(QUANTILES, values):
            rows.append(
                {
                    "sampling": "day_blocks",
                    "measure": measure,
                    "percentile": quantile,
                    "value": float(value),
                }
            )
    return rows


def fan_table(simulated: Paths) -> pa.Table:
    columns = {"session": simulated.steps.tolist()}
    return pa.table(columns | {f"p{b}": simulated.fan[b].tolist() for b in BANDS})


def figures_of(simulated: Paths, nets: np.ndarray) -> dict:
    rupees = {band: path / PAISE_PER_RUPEE for band, path in simulated.fan.items()}
    deepest = simulated.max_drawdown / PAISE_PER_RUPEE
    seen = float(drawdowns(nets[None, :])[0][0]) / PAISE_PER_RUPEE
    low, high = np.percentile(deepest, (5, 95))
    title = "The profit so far, the days drawn again"
    return {
        FAN: fan_chart(simulated.steps, rupees, title, "trading day", "₹"),
        DRAWDOWN: interval_distribution(
            deepest,
            seen,
            [float(low), float(high)],
            "The biggest fall, the days drawn again",
            "₹ biggest fall",
        ),
    }


def ruin_item(view: View, simulated: Paths, level: float, size, params, seed):
    capital = view.record["capital_paise"]
    params = params | {"ruin_level": level, "interval": RUIN_INTERVAL}
    if capital is None:
        return item(None, size, PROBABILITY, RUIN_METHOD, params, needs="capital")
    share, ci = ruin_of(simulated.lowest, capital, level)
    return item(share, size, PROBABILITY, RUIN_METHOD, params, ci, seed)


def unknown_items(reason: str, size: int, level: float) -> dict:
    said = {"reason": reason}
    found = {
        key: item(
            None, size, MEASURES[measure], SPREAD_METHOD, spread_params(measure) | said
        )
        for key, measure in SPREADS.items()
    }
    params = {"ruin_level": level, "assumes": ASSUMES, "interval": RUIN_INTERVAL}
    return found | {RUIN: item(None, size, PROBABILITY, RUIN_METHOD, params | said)}


def why_not(days: Days) -> str | None:
    if not days.known:
        return UNKNOWN_DAY
    if len(days.net) < FEWEST_DAYS:
        return f"fewer than {FEWEST_DAYS} days: {len(days.net)}"
    return FLAT if np.ptp(days.net) == 0 else None


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters, NAME, PATHS)
    level = ruin_level(parameters)
    days = days_of(view)
    size = len(days.net)
    reason = why_not(days)
    if reason is not None:
        return Output(items=unknown_items(reason, size, level))
    block = block_length(days.net)
    simulated = simulate(days.net, block, reps, seeded.rng)
    params = {"paths": reps, "block": block}
    items = {
        key: spread_item(
            getattr(simulated, measure), measure, size, params, seeded.seed
        )
        for key, measure in SPREADS.items()
    }
    ruin_params = {"paths": reps, "block": block, "assumes": ASSUMES}
    items[RUIN] = ruin_item(view, simulated, level, size, ruin_params, seeded.seed)
    return Output(
        items=items,
        tables={
            NAME: pa.Table.from_pylist(quantile_rows(simulated)),
            FAN: fan_table(simulated),
        },
        figures=figures_of(simulated, days.net),
    )


SPREADS = {f"{NAME}.{SAMPLED}.{measure}": measure for measure in MEASURES}
RUIN = f"{NAME}.{SAMPLED}.ruin"
ITEMS = (*SPREADS, RUIN)
ANALYSIS = Analysis(NAME, ITEMS, (NAME, FAN), (FAN, DRAWDOWN), compute)
