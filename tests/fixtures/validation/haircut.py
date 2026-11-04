"""Write haircut.json: Harvey and Liu's haircut Sharpe ratio, from SciPy and statsmodels.

Run from the repository root, with the worker's environment:

    python/.venv/bin/python tests/fixtures/validation/haircut.py

Each family's p-value comes from the series itself, by scipy.stats.ttest_1samp
with alternative="greater", doubled and capped at 1: the two-sided p-value of a
trial ahead of zero, and 1 for a loser, which is no evidence of an edge and must
not rank ahead of the best in Holm or BHY. The Rust works from the Sharpe ratios
instead, so the two share neither the t nor the tail. multipletests adjusts all
of them, and scipy.stats.t.isf inverts the result.

`flat` is series.json's twelve trials, whose best no adjustment leaves anything
of; `lifted` adds each trial an edge of its own, so the three adjustments part;
`losers` adds six mirror images of the lifted trials, each a strong loser;
`independent` is Harvey and Liu's 240 months at an annualised 0.75 with N = 200.
"""

from __future__ import annotations

import json
import math
from pathlib import Path

import numpy as np
from scipy import stats
from statsmodels.stats.multitest import multipletests

HERE = Path(__file__).resolve().parent
MONTHS_A_YEAR = 12
METHODS = {"bonferroni": "bonferroni", "holm": "holm", "bhy": "fdr_by"}
LIFT_PAISE = 32000.0
THIRD_SMALLEST = 2
MIRRORED = 6


def inverted(sharpe: float, sessions: int, p_value: float) -> dict[str, float]:
    t = float(stats.t.isf(p_value / 2, sessions - 1))
    held = t / math.sqrt(sessions)
    return {"p_value": p_value, "sharpe": held, "haircut": 1 - held / sharpe}


def family(series: np.ndarray) -> dict:
    sessions = series.shape[1]
    tested = stats.ttest_1samp(series, 0.0, axis=1, alternative="greater")
    p_values = np.minimum(1.0, 2.0 * tested.pvalue)
    sharpes = series.mean(axis=1) / series.std(axis=1, ddof=1)
    adjusted = {
        name: multipletests(p_values, method=method)[1]
        for name, method in METHODS.items()
    }

    def chosen(at: int) -> dict:
        sharpe = float(sharpes[at])
        held = {
            name: inverted(sharpe, sessions, float(values[at]))
            for name, values in adjusted.items()
        }
        return {
            "at": at,
            "t": float(tested.statistic[at]),
            "single": float(p_values[at]),
            **held,
        }

    best = int(np.argmax(sharpes))
    third = int(np.argsort(p_values)[THIRD_SMALLEST])
    return {
        "sessions": sessions,
        "sharpes": [float(value) for value in sharpes],
        "chosen": [chosen(best), chosen(third)],
    }


def independent() -> dict:
    months, trials, annual = 240, 200, 0.75
    sharpe = annual / math.sqrt(MONTHS_A_YEAR)
    t = sharpe * math.sqrt(months)
    single = float(2 * stats.t.sf(t, months - 1))
    adjusted = 1 - (1 - single) ** trials
    return {
        "sessions": months,
        "trials": trials,
        "observed": sharpe,
        "single": single,
        **inverted(sharpe, months, adjusted),
    }


def main() -> None:
    fixture = json.loads((HERE / "series.json").read_text(encoding="utf-8"))
    series = np.array(fixture["trials"], dtype=np.float64)
    lifts = LIFT_PAISE * np.arange(series.shape[0], dtype=np.float64)[:, None] / 4
    lifted = series + lifts
    expected = {
        "flat": family(series),
        "lifted": family(lifted),
        "losers": family(np.concatenate([lifted, -lifted[MIRRORED:]])),
        "independent": independent(),
    }
    path = HERE / "haircut.json"
    path.write_text(json.dumps(expected, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
