import numpy as np

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.analyses.best_two import shared_excess
from ssp_worker.compare_inputs import CompareView
from ssp_worker.comparison import compare, why_uncompared
from ssp_worker.report import item
from ssp_worker.series import days_from

NAME = "compared_sharpe"
DIFFERENCE = f"{NAME}.difference"
REPS = 4999
UNIT = "daily Sharpe ratio, the first run's less the second's"
METHOD = (
    "Ledoit and Wolf's studentised circular block bootstrap of the difference of "
    "two Sharpe ratios of the daily excess returns, over the days both runs share"
)
LOW_POWER = "at this length no significant difference is the expected outcome"


def unknown(reason: str, size: int, params: dict) -> Output:
    found = item(None, size, UNIT, METHOD, params | {"reason": reason})
    return Output(items={DIFFERENCE: found})


def compute(subject: CompareView, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters, NAME, REPS)
    first, second = subject.runs
    params = {"compared": [first.run_id, second.run_id]}
    gone = [run.run_id for run in subject.runs if not days_from(run.daily).known]
    if gone:
        return unknown(f"runs {gone} have an unknown day", 0, params)
    shared = shared_excess(first, second)
    if shared is None:
        found = item(None, 0, UNIT, METHOD, params, needs="capital")
        return Output(items={DIFFERENCE: found})
    series, deducted = shared
    size = len(series[0])
    held = [len(days_from(run.daily).dates) for run in subject.runs]
    params["days_not_shared"] = [days - size for days in held]
    if size == 0:
        return unknown("the two runs share no day", size, params)
    if np.array_equal(*series):
        return unknown("the two runs made the same days", size, params)
    found = compare(series[0], series[1], reps, seeded.rng)
    if found is None:
        return unknown(why_uncompared(*series, params["compared"]), size, params)
    params |= {
        "p_value": found.p_value,
        "standard_error": found.standard_error,
        "block": found.block,
        "reps": reps,
        "reading": LOW_POWER,
    }
    if not deducted:
        params["label"] = "Sharpe of P&L: no risk-free rate deducted"
    result = item(found.difference, size, UNIT, METHOD, params, found.ci, seeded.seed)
    return Output(items={DIFFERENCE: result})


ANALYSIS = Analysis(NAME, (DIFFERENCE,), (), (), compute)
