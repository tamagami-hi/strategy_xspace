import json
import statistics

import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.analyses.sweep_charts import in_order, matching
from ssp_worker.figures.bars import bars
from ssp_worker.figures.calendar import heatmap
from ssp_worker.inputs import SweepView, Trial
from ssp_worker.report import item
from ssp_worker.trials import MINIMISED, score_of

PLATEAU = "walk_forward.plateau"
TABLE = "walk_forward_plateau"
FIGURE = "walk_forward_plateau"
METHOD = (
    "mean in-sample objective of the trials one step from the chosen in one "
    "parameter, over the chosen's; the chosen over that mean for a minimised "
    "objective; the median of the windows"
)
READING = "near one the chosen sits on a plateau; far below one, on a spike"
IN_SAMPLE_ONLY = (
    "only the chosen trial is run out of sample, so the out-of-sample objective "
    "over the grid is not in the files: the map is in sample"
)
NO_NEIGHBOUR = "no trial one step from the chosen in one parameter"


def trained_of(sweep: SweepView, number: int) -> list[Trial]:
    held = [t for t in sweep.trials if t.window == number and t.is_oos is not True]
    return sorted(held, key=lambda trial: trial.index)


def steps_apart(trial: Trial, chosen: Trial, values: dict) -> bool:
    names = set(trial.parameters) | set(chosen.parameters)
    moved = [n for n in names if trial.parameters.get(n) != chosen.parameters.get(n)]
    if len(moved) != 1:
        return False
    order = values[moved[0]]
    at = order.index(chosen.parameters.get(moved[0]))
    return abs(order.index(trial.parameters.get(moved[0])) - at) == 1


def neighbours_of(chosen: Trial, trained: list[Trial], objective: str) -> list[Trial]:
    names = sorted({name for trial in trained for name in trial.parameters})
    values = {
        name: in_order(trial.parameters.get(name) for trial in trained)
        for name in names
    }
    return [
        trial
        for trial in trained
        if score_of(trial, objective) is not None and steps_apart(trial, chosen, values)
    ]


def ratio_of(chosen: float, mean: float, objective: str) -> float | None:
    if objective in MINIMISED:
        return chosen / mean if mean > 0 and chosen > 0 else None
    return mean / chosen if chosen > 0 else None


def window_of(number: int, chosen: Trial, trained: list[Trial], objective: str):
    near = neighbours_of(chosen, trained, objective)
    score = score_of(chosen, objective)
    found = {
        "window": number,
        "chosen_trial": chosen.index,
        "chosen_objective": score,
        "neighbours": [trial.index for trial in near],
    }
    if not near:
        return found | {"ratio": None, "reason": NO_NEIGHBOUR}
    mean = statistics.fmean(score_of(trial, objective) for trial in near)
    ratio = ratio_of(score, mean, objective)
    found |= {"neighbour_mean": mean, "ratio": ratio}
    if ratio is None:
        side = "its neighbours' mean or " if objective in MINIMISED else ""
        found["reason"] = f"{side}the chosen trial's {objective} is not above zero"
    return found


def rows_of(number: int, chosen: Trial, trained: list[Trial], near: set, objective):
    return [
        {
            "window": number,
            "trial_index": trial.index,
            "parameters": json.dumps(trial.parameters, sort_keys=True),
            "in_sample_objective": score_of(trial, objective),
            "chosen": trial.index == chosen.index,
            "neighbour": trial.index in near,
        }
        for trial in trained
    ]


def table_of(rows: list[dict]) -> pa.Table:
    schema = pa.schema(
        [
            ("window", pa.int32()),
            ("trial_index", pa.int32()),
            ("parameters", pa.string()),
            ("in_sample_objective", pa.float64()),
            ("chosen", pa.bool_()),
            ("neighbour", pa.bool_()),
        ]
    )
    return pa.Table.from_pylist(rows, schema=schema)


def figure_of(number: int, chosen: Trial, trained: list[Trial], objective: str):
    names = sorted({name for trial in trained for name in trial.parameters})
    if not names:
        return None
    title = f"{objective} in sample over the grid, window {number}"
    if len(names) == 1:
        values = in_order(trial.parameters.get(names[0]) for trial in trained)
        held = sorted(trained, key=lambda t: values.index(t.parameters.get(names[0])))
        return bars(
            [str(trial.parameters.get(names[0])) for trial in held],
            [score_of(trial, objective) for trial in held],
            title,
            names[0],
            objective,
        )
    return pair_of(names[0], names[1], chosen, trained, objective, title)


def pair_of(first, second, chosen, trained, objective, title) -> go.Figure:
    held = [trial for trial in trained if matching(trial, chosen, (first, second))]
    columns = in_order(trial.parameters.get(first) for trial in held)
    rows = in_order(trial.parameters.get(second) for trial in held)
    cells = [[None] * len(columns) for _ in rows]
    for trial in held:
        row = rows.index(trial.parameters.get(second))
        cells[row][columns.index(trial.parameters.get(first))] = score_of(
            trial, objective
        )
    held_text = (
        ", the other parameters held at the chosen's"
        if len(chosen.parameters) > 2
        else ""
    )
    return heatmap(
        [str(value) for value in columns],
        [str(value) for value in rows],
        cells,
        f"{title}{held_text}",
        first,
        second,
        scale=objective,
    )


def unknown(reason: str) -> dict:
    return item(None, 0, "ratio", METHOD, {"reason": reason})


def plateau(sweep: SweepView, chosen: dict[int, Trial]):
    found, rows, figures = [], [], {}
    for number, best in sorted(chosen.items()):
        trained = trained_of(sweep, number)
        window = window_of(number, best, trained, sweep.objective)
        found.append(window)
        rows += rows_of(
            number, best, trained, set(window["neighbours"]), sweep.objective
        )
        figure = figure_of(number, best, trained, sweep.objective)
        if figure is not None:
            figures[f"{FIGURE}_{number}"] = figure
    ratios = [window["ratio"] for window in found]
    params = {"windows": found, "reading": READING, "in_sample_only": IN_SAMPLE_ONLY}
    missing = [window["window"] for window in found if window["ratio"] is None]
    value = None if missing else statistics.median(ratios)
    if missing:
        params["reason"] = f"windows {missing} have no ratio to their neighbours"
    return (
        item(value, len(found), "ratio", METHOD, params),
        {TABLE: table_of(rows)},
        figures,
    )
