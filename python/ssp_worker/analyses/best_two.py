import numpy as np

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.comparison import compare
from ssp_worker.inputs import SweepView
from ssp_worker.report import item
from ssp_worker.trials import matrix_of, ranked

NAME = "sharpe_difference"
BEST_TWO = f"{NAME}.best_two"
REPS = 4999
UNIT = "daily Sharpe ratio, the best trial's less the second's"
METHOD = (
    "Ledoit and Wolf's studentised circular block bootstrap of the difference of "
    "two Sharpe ratios, the best two trials by the objective"
)
LOW_POWER = "at this length no significant difference is the expected outcome"


def unknown(reason: str, size: int) -> Output:
    found = item(None, size, UNIT, METHOD, {"reason": reason})
    return Output(items={BEST_TWO: found})


def compute(sweep: SweepView, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters, NAME, REPS)
    matrix = matrix_of(sweep)
    size = len(matrix.dates)
    order = ranked(matrix.trials, sweep.objective)
    if len(order) < 2:
        return unknown(f"fewer than 2 trials scored on {sweep.objective}", size)
    place = {trial.index: column for column, trial in enumerate(matrix.trials)}
    first, second = order[0], order[1]
    series = (matrix.pnl[:, place[first.index]], matrix.pnl[:, place[second.index]])
    if np.array_equal(*series):
        return unknown("the best two trials made the same days", size)
    found = compare(series[0], series[1], reps, seeded.rng)
    if found is None:
        return unknown("too few days, or a trial that does not vary", size)
    params = {
        "objective": sweep.objective,
        "trials": [first.index, second.index],
        "p_value": found.p_value,
        "standard_error": found.standard_error,
        "block": found.block,
        "reps": reps,
        "reading": LOW_POWER,
    }
    best = item(found.difference, size, UNIT, METHOD, params, found.ci, seeded.seed)
    return Output(items={BEST_TWO: best})


ANALYSIS = Analysis(NAME, (BEST_TWO,), (), (), compute)
