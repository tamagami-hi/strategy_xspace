"""Write cscv.json: PBO by CSCV on series.json, with explicit combinations in NumPy.

Run from the repository root, with the worker's environment:

    python/.venv/bin/python tests/fixtures/validation/cscv.py

Algorithm 2.3 of Bailey, Borwein, Lopez de Prado and Zhu, written out as the
validation reference gives it: every half of S contiguous groups in turn is the
test set, the rest the training set, each trial's Sharpe ratio worked from its
own rows, itertools.combinations for the splits and scipy.stats.rankdata for
the rank. Nothing here uses the per-group sums the Rust does. numpy.array_split
makes the groups, so they differ by a session at most. `splits` lists every combination, in order,
for the cases small enough to print; every case gives its degradation from
scipy.stats.linregress. `flat` repeats it after zeroing the sessions `zeroed`
names, the first trial for good and the others over the first 35 sessions, which
end on a group's edge at S = 6: a trial or a half with no trade has a Sharpe ratio
of 0 (VAL-5), and rankdata's average shares the rank of the trials that tie there.
No half is left with one session that is not zero: every such trial's Sharpe is
1 / sqrt(n), tied in exact arithmetic and apart in rounding.
"""

from __future__ import annotations

import json
from itertools import combinations
from pathlib import Path

import numpy as np
from scipy import stats

HERE = Path(__file__).resolve().parent
LISTED = (2, 4, 6)
CASES = (4, 6, 8, 16)
FLAT_CASES = (2, 4, 6)
ZEROED = (
    {"trial": 2, "from": 0, "to": 68},
    {"trial": 1, "from": 0, "to": 35},
    {"trial": 5, "from": 0, "to": 35},
    {"trial": 8, "from": 0, "to": 35},
)


def groups_of(sessions: int, groups: int) -> list[np.ndarray]:
    return np.array_split(np.arange(sessions), groups)


def sharpes(series: np.ndarray, rows: np.ndarray) -> np.ndarray:
    chosen = series[:, rows]
    deviations = chosen.std(axis=1, ddof=1)
    flat = deviations == 0
    return np.where(flat, 0.0, chosen.mean(axis=1) / np.where(flat, 1.0, deviations))


def case(series: np.ndarray, groups: int) -> dict:
    trials, sessions = series.shape
    blocks = groups_of(sessions, groups)
    splits = []
    for test in combinations(range(groups), groups // 2):
        train = [group for group in range(groups) if group not in test]
        held = sharpes(series, np.concatenate([blocks[group] for group in train]))
        tried = sharpes(series, np.concatenate([blocks[group] for group in test]))
        chosen = int(np.argmax(held))
        share = stats.rankdata(tried, method="average")[chosen] / (trials + 1)
        splits.append(
            {
                "in_sample": float(held[chosen]),
                "out_of_sample": float(tried[chosen]),
                "logit": float(np.log(share / (1 - share))),
            }
        )
    logits = np.array([split["logit"] for split in splits])
    inside = np.array([split["in_sample"] for split in splits])
    outside = np.array([split["out_of_sample"] for split in splits])
    fitted = stats.linregress(inside, outside)
    found = {
        "groups": groups,
        "combinations": len(splits),
        "pbo": float(np.mean(logits <= 0)),
        "logit_sum": float(logits.sum()),
        "slope": float(fitted.slope),
        "intercept": float(fitted.intercept),
        "in_sample_mean": float(inside.mean()),
        "out_of_sample_mean": float(outside.mean()),
        "loss": float(np.mean(outside < 0)),
    }
    if groups in LISTED:
        found["splits"] = splits
    return found


def main() -> None:
    fixture = json.loads((HERE / "series.json").read_text(encoding="utf-8"))
    series = np.array(fixture["trials"], dtype=np.float64)
    flat = series.copy()
    for one in ZEROED:
        flat[one["trial"], one["from"] : one["to"]] = 0.0
    expected = {
        "cases": [case(series, groups) for groups in CASES],
        "zeroed": list(ZEROED),
        "flat": [case(flat, groups) for groups in FLAT_CASES],
    }
    path = HERE / "cscv.json"
    path.write_text(json.dumps(expected, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
