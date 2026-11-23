import numpy as np

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.comparison import compare, why_uncompared
from ssp_worker.inputs import SweepView, Trial
from ssp_worker.report import item
from ssp_worker.series import days_from, excess_returns
from ssp_worker.trials import best_unknown, counts_of, matrix_of, ranked

NAME = "sharpe_difference"
BEST_TWO = f"{NAME}.best_two"
REPS = 4999
UNIT = "daily Sharpe ratio, the best trial's less the second's"
METHOD = (
    "Ledoit and Wolf's studentised circular block bootstrap of the difference of "
    "two Sharpe ratios of the daily excess returns, the best two trials by the "
    "objective"
)
LOW_POWER = (
    "at this length no significant difference is the expected outcome, and this "
    "pair was chosen as the best, which the test does not correct for"
)


def unknown(reason: str, size: int, counts: dict) -> Output:
    found = item(None, size, UNIT, METHOD, counts | {"reason": reason})
    return Output(items={BEST_TWO: found})


def excess_by_day(trial: Trial) -> tuple[dict, bool] | None:
    days = days_from(trial.daily)
    found = excess_returns(days, trial.record)
    return (
        None if found is None else (dict(zip(days.dates, found.values)), found.deducted)
    )


def shared_excess(first: Trial, second: Trial):
    one, other = excess_by_day(first), excess_by_day(second)
    if one is None or other is None:
        return None
    days = sorted(set(one[0]) & set(other[0]))
    series = (
        np.array([one[0][day] for day in days]),
        np.array([other[0][day] for day in days]),
    )
    return series, one[1] and other[1]


def compute(sweep: SweepView, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters, NAME, REPS)
    matrix = matrix_of(sweep)
    counts = counts_of(sweep, matrix)
    size = len(matrix.dates)
    reason = best_unknown(sweep)
    if reason is not None:
        return unknown(reason, size, counts)
    order = ranked(sweep.trials, sweep.objective)
    if len(order) < 2:
        return unknown("fewer than 2 trials", size, counts)
    first, second = order[0], order[1]
    gone = [t.index for t in (first, second) if t.index in matrix.left_out]
    if gone:
        return unknown(
            f"trials {gone}, of the best two, have an unknown day", size, counts
        )
    shared = shared_excess(first, second)
    if shared is None:
        found = item(None, size, UNIT, METHOD, counts, needs="capital")
        return Output(items={BEST_TWO: found})
    series, deducted = shared
    size = len(series[0])
    if size == 0:
        return unknown("the best two trials share no day", size, counts)
    if np.array_equal(*series):
        return unknown("the best two trials made the same days", size, counts)
    found = compare(series[0], series[1], reps, seeded.rng)
    if found is None:
        names = [f"trial {trial.index}" for trial in (first, second)]
        return unknown(why_uncompared(*series, names), size, counts)
    params = counts | {
        "objective": sweep.objective,
        "compared": [first.index, second.index],
        "p_value": found.p_value,
        "standard_error": found.standard_error,
        "block": found.block,
        "reps": reps,
        "reading": LOW_POWER,
    }
    if not deducted:
        params["label"] = "Sharpe of P&L: no risk-free rate deducted"
    best = item(found.difference, size, UNIT, METHOD, params, found.ci, seeded.seed)
    return Output(items={BEST_TWO: best})


ANALYSIS = Analysis(NAME, (BEST_TWO,), (), (), compute)
