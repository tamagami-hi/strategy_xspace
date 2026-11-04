from dataclasses import dataclass
from datetime import date

import numpy as np

from ssp_worker.inputs import SweepView, Trial
from ssp_worker.series import days_from

MINIMISED = {
    "max_drawdown",
    "max_drawdown_trading_days",
    "max_drawdown_calendar_days",
    "intraday_max_drawdown",
    "ulcer_index",
}


@dataclass(frozen=True)
class Matrix:
    dates: tuple[date, ...]
    pnl: np.ndarray
    trials: tuple[Trial, ...]
    left_out: tuple[int, ...]


def matrix_of(sweep: SweepView) -> Matrix:
    known, left_out = [], []
    for trial in sweep.trials:
        days = days_from(trial.daily)
        if days.known and len(days.net):
            known.append((trial, dict(zip(days.dates, days.net))))
        else:
            left_out.append(trial.index)
    if not known:
        return Matrix((), np.zeros((0, 0)), (), tuple(left_out))
    common = sorted(set.intersection(*(set(series) for _, series in known)))
    columns = [[series[day] for day in common] for _, series in known]
    pnl = np.array(columns, dtype=np.float64).T.reshape(len(common), len(known))
    return Matrix(
        tuple(common), pnl, tuple(trial for trial, _ in known), tuple(left_out)
    )


def score_of(trial: Trial, objective: str) -> float | None:
    found = trial.metrics.get(objective)
    value = found.get("value") if isinstance(found, dict) else None
    return float(value) if type(value) in (int, float) else None


def ranked(trials, objective: str) -> list[Trial]:
    scored = [trial for trial in trials if score_of(trial, objective) is not None]
    sign = 1 if objective in MINIMISED else -1
    return sorted(
        scored, key=lambda trial: (sign * score_of(trial, objective), trial.index)
    )
