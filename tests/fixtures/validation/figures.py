"""Write figures.json: each trial's Newey-West t and its adjusted p-values on series.json.

Run from the repository root, with the worker's environment:

    python/.venv/bin/python tests/fixtures/validation/figures.py

The t is statsmodels' OLS of the series on a constant with HAC errors, Bartlett
kernel, without the small-sample correction, as the validation reference's
formula has it; the lag is the reference's floor(4 (T/100)^(2/9)). The p-value is
one-sided against zero on N(0, 1), and multipletests adjusts all twelve together.
Each trial is lifted by `lift` paise a day times its place, so the p-values spread.
`flat` adds two trials that never traded: t is 0, so p is 0.5, and N is 14 (VAL-5);
its `haircut` is the best trial's, haircut.py's steps over all 14, a flat trial's
p-value being 1.
"""

from __future__ import annotations

import json
import math
from pathlib import Path

import numpy as np
import statsmodels.api as sm
from scipy import stats
from statsmodels.stats.multitest import multipletests

HERE = Path(__file__).resolve().parent
LIFT_PAISE = 8000.0
FLAT_TRIALS = 2
HAIRCUTS = {"bonferroni": "bonferroni", "holm": "holm", "bhy": "fdr_by"}


def newey_west_t(series: np.ndarray, lags: int) -> float:
    constant = np.ones(series.size)
    fitted = sm.OLS(series, constant).fit(
        cov_type="HAC", cov_kwds={"maxlags": lags, "use_correction": False}
    )
    return float(fitted.tvalues[0])


def adjusted(p_values: list[float]) -> dict[str, list[float]]:
    return {
        "holm": [float(p) for p in multipletests(p_values, method="holm")[1]],
        "benjamini_hochberg": [
            float(p) for p in multipletests(p_values, method="fdr_bh")[1]
        ],
        "benjamini_yekutieli": [
            float(p) for p in multipletests(p_values, method="fdr_by")[1]
        ],
    }


def haircuts(series: np.ndarray) -> dict:
    sessions = series.shape[1]
    sharpes = series.mean(axis=1) / series.std(axis=1, ddof=1)
    tested = stats.ttest_1samp(series, 0.0, axis=1, alternative="greater")
    doubled = np.minimum(1.0, 2.0 * tested.pvalue)
    p_values = np.concatenate([doubled, np.ones(FLAT_TRIALS)])
    best = int(np.argmax(sharpes))

    def held(method: str) -> dict[str, float]:
        p_value = float(multipletests(p_values, method=method)[1][best])
        kept = float(stats.t.isf(p_value / 2, sessions - 1)) / math.sqrt(sessions)
        return {
            "p_value": p_value,
            "sharpe": kept,
            "haircut": 1 - kept / float(sharpes[best]),
        }

    return {
        "best": best,
        **{name: held(method) for name, method in HAIRCUTS.items()},
    }


def main() -> None:
    fixture = json.loads((HERE / "series.json").read_text(encoding="utf-8"))
    series = np.array(fixture["trials"], dtype=np.float64)
    series = series + LIFT_PAISE * np.arange(series.shape[0], dtype=np.float64)[:, None]
    lags = math.floor(4 * (series.shape[1] / 100) ** (2 / 9))
    t_values = [newey_west_t(row, lags) for row in series]
    p_values = [float(stats.norm.sf(t)) for t in t_values]
    flat_t = t_values + [0.0] * FLAT_TRIALS
    flat_p = [float(stats.norm.sf(t)) for t in flat_t]
    expected = {
        "lift": LIFT_PAISE,
        "lags": lags,
        "t": t_values,
        "p_values": p_values,
        **adjusted(p_values),
        "flat": {
            "t": flat_t,
            "p_values": flat_p,
            **adjusted(flat_p),
            "haircut": haircuts(series),
        },
    }
    path = HERE / "figures.json"
    path.write_text(json.dumps(expected, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
