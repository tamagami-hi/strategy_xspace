import itertools
import json
import re

import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.bars import bars
from ssp_worker.figures.calendar import heatmap
from ssp_worker.inputs import SweepView, Trial
from ssp_worker.report import item
from ssp_worker.trials import MINIMISED, best_unknown, ranked, score_of

NAME = "sweep_charts"
BEST = f"{NAME}.best"
SURFACE = "sweep_surface"
MOST_PAIRS = 15
METHOD = "the best trial by the sweep's objective, as Rust scored it"
HELD = "the other parameters held at the best trial's values"


def safe(name: str) -> str:
    return re.sub(r"[^A-Za-z0-9_]", "_", name)


def names_of(trials) -> list[str]:
    return sorted({name for trial in trials for name in trial.parameters})


def in_order(values) -> list:
    found = {json.dumps(value, sort_keys=True): value for value in values}
    numeric = all(type(value) in (int, float) for value in found.values())
    return sorted(found.values(), key=(float if numeric else str))


def matching(trial: Trial, best: Trial, free: tuple) -> bool:
    return all(
        trial.parameters.get(name) == value
        for name, value in best.parameters.items()
        if name not in free
    )


def heatmap_of(first, second, trials, best, objective):
    held = [trial for trial in trials if matching(trial, best, (first, second))]
    columns = in_order(trial.parameters.get(first) for trial in held)
    rows = in_order(trial.parameters.get(second) for trial in held)
    cells = [[None] * len(columns) for _ in rows]
    for trial in held:
        row = rows.index(trial.parameters.get(second))
        cells[row][columns.index(trial.parameters.get(first))] = score_of(
            trial, objective
        )
    return heatmap(
        [str(value) for value in columns],
        [str(value) for value in rows],
        cells,
        f"{objective} over {first} and {second}, {HELD}",
        first,
        second,
        scale=objective,
    )


def stability_of(name, trials, best, objective):
    held = [trial for trial in trials if matching(trial, best, (name,))]
    values = in_order(trial.parameters.get(name) for trial in held)
    held = sorted(held, key=lambda trial: values.index(trial.parameters.get(name)))
    return bars(
        [str(trial.parameters.get(name)) for trial in held],
        [score_of(trial, objective) for trial in held],
        f"{objective} around the best {name}, {HELD}",
        name,
        objective,
    )


def surface_of(trials, names, objective) -> pa.Table:
    columns = {
        "trial_index": [trial.index for trial in trials],
        "objective": pa.array(
            [score_of(trial, objective) for trial in trials], pa.float64()
        ),
    }
    for name in names:
        columns[f"parameter_{safe(name)}"] = [
            json.dumps(trial.parameters.get(name)) for trial in trials
        ]
    return pa.table(columns)


def compute(sweep: SweepView, seeded: Seeded, parameters: dict) -> Output:
    trials, objective = sweep.trials, sweep.objective
    order = ranked(trials, objective)
    if not order:
        reason = f"no trial scored on {objective}"
        found = item(None, len(trials), objective, METHOD, {"reason": reason})
        return Output(items={BEST: found})
    best = order[0]
    names = names_of(trials)
    figures = {
        f"sweep_stability_{safe(name)}": stability_of(name, trials, best, objective)
        for name in names
    }
    pairs = list(itertools.combinations(names, 2))
    for first, second in pairs[:MOST_PAIRS]:
        figures[f"sweep_heatmap_{safe(first)}_{safe(second)}"] = heatmap_of(
            first, second, trials, best, objective
        )
    unsure = best_unknown(sweep)
    params = {
        "objective": objective,
        "direction": "minimise" if objective in MINIMISED else "maximise",
        "trial_index": best.index,
        "parameters": best.parameters,
        "scored": len(order),
        "pairs": len(pairs),
    }
    value = score_of(best, objective)
    if unsure is not None:
        value, params = None, params | {"reason": unsure}
    return Output(
        items={BEST: item(value, len(trials), objective, METHOD, params)},
        tables={SURFACE: surface_of(trials, names, objective)},
        figures=figures,
    )


ANALYSIS = Analysis(NAME, (BEST,), (SURFACE,), (), compute)
