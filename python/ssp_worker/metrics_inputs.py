import math
from dataclasses import replace
from pathlib import Path

from ssp_worker.inputs import InputRefused, View, parse_json, read_hashed
from ssp_worker.left_out import left_out_label

METRICS_FILE = "view/metrics.json"
HEADLINE = {
    "net_pnl": "paise",
    "es_95": "paise",
    "max_drawdown": "paise",
    "sharpe": "number",
    "calmar": "number",
    "psr_0": "ratio",
    "min_trl": "days",
}


def figure_of(path: Path, found: dict, name: str, unit: str) -> float:
    metric = found.get(name)
    if not isinstance(metric, dict) or "value" not in metric:
        raise InputRefused(f"{path} holds no {name} with a value")
    if metric.get("unit") != unit:
        raise InputRefused(f"{path}: {name} is not in {unit}: {metric.get('unit')!r}")
    value = metric["value"]
    if value is None:
        return math.nan
    if type(value) not in (int, float):
        raise InputRefused(f"{path}: {name} is not a number or null: {value!r}")
    return value


def read_metrics(folder: Path, view: View) -> View:
    path = folder / METRICS_FILE
    if not path.is_file():
        return view
    hashes = dict(view.hashes)
    found = parse_json(path, read_hashed(path, hashes, METRICS_FILE))
    metrics = {
        name: figure_of(path, found, name, unit) for name, unit in HEADLINE.items()
    }
    said = left_out_label(found)
    return replace(view, hashes=hashes, metrics=metrics, left_out=said)
