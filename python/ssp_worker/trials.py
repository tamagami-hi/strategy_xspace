from dataclasses import dataclass
from datetime import date

import numpy as np

from ssp_worker.inputs import SweepView, Trial
from ssp_worker.series import days_from

SHARPE_KEYS = {"sharpe", "sharpe_lo"}
MINIMISED = {
    "max_drawdown",
    "max_drawdown_trading_days",
    "max_drawdown_calendar_days",
    "intraday_max_drawdown",
    "ulcer_index",
}
COUNTS_TRADES = {
    "net_pnl_per_lot",
    "win_rate",
    "payoff_ratio",
    "profit_factor",
    "expectancy_trade",
    "sqn",
}


@dataclass(frozen=True)
class Matrix:
    dates: tuple[date, ...]
    pnl: np.ndarray
    trials: tuple[Trial, ...]
    left_out: tuple[int, ...]
    days_not_shared: int = 0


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
    every_day = set().union(*(set(series) for _, series in known))
    return Matrix(
        tuple(common),
        pnl,
        tuple(trial for trial, _ in known),
        tuple(left_out),
        len(every_day) - len(common),
    )


def counts_of(sweep: SweepView, matrix: Matrix) -> dict:
    return {
        "trials": sweep.trials_total,
        "left_out": list(matrix.left_out),
        "not_in_summary": sweep.trials_total - len(sweep.trials),
        "days_not_shared": matrix.days_not_shared,
        "flat_trials": sum(never_traded(trial) for trial in sweep.trials),
    }


def absent_reason(sweep: SweepView) -> str | None:
    absent = sweep.trials_total - len(sweep.trials)
    if absent == 0:
        return None
    return f"{absent} of the {sweep.trials_total} trials are not in the summary"


def incomplete_reason(sweep: SweepView, matrix: Matrix) -> str | None:
    if matrix.left_out:
        count = len(matrix.left_out)
        return f"{count} of the {sweep.trials_total} trials have an unknown day"
    return absent_reason(sweep)


def best_unknown(sweep: SweepView) -> str | None:
    unscored = [
        trial.index
        for trial in sweep.trials
        if score_of(trial, sweep.objective) is None and not never_traded(trial)
    ]
    if unscored:
        return f"trials {unscored} have no {sweep.objective}, so any could be the best"
    return absent_reason(sweep)


def never_traded(trial: Trial) -> bool:
    days = days_from(trial.daily)
    return days.known and not days.traded.any() and not days.net.any()


def score_of(trial: Trial, objective: str) -> float | None:
    found = trial.metrics.get(objective)
    value = found.get("value") if isinstance(found, dict) else None
    if value is None and objective in SHARPE_KEYS and never_traded(trial):
        return 0.0
    return float(value) if type(value) in (int, float) else None


def legs_after(trial: Trial, objective: str) -> bool:
    by_unit = objective in COUNTS_TRADES
    return by_unit and trial.metrics.get("trades_counted", "legs") != "positions"


def ranked(trials, objective: str) -> list[Trial]:
    scored = [trial for trial in trials if score_of(trial, objective) is not None]
    sign = 1 if objective in MINIMISED else -1
    return sorted(
        scored,
        key=lambda trial: (
            legs_after(trial, objective),
            sign * score_of(trial, objective),
            trial.index,
        ),
    )
