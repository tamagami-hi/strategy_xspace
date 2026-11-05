"""Write cpcv.json: CPCV's out-of-sample paths on series.json, assembled day by day.

Run from the repository root, with the worker's environment:

    python/.venv/bin/python tests/fixtures/validation/cpcv.py

Lopez de Prado's combinatorial split with N = S groups and k = S / 2 test groups,
worked on whole arrays: a boolean matrix says which groups each split tests, its
running sum down each column says which path each test piece joins, and a T-long
row per path takes the chosen trial's days where that piece falls, so each path's
Sharpe ratio comes from its own days. The Rust merges per-group statistics instead.
The trial chosen is the one with the best Sharpe ratio on the training groups, by
numpy.argmax. For S = 6 the path of every piece is checked against skfolio's own
get_path_ids, as committed in tests/fixtures/examples/metrics/sweep.json.

`flat` repeats it after cscv.json's `zeroed` sessions: a path with no trade reads a
Sharpe ratio of 0 (VAL-5).
"""

from __future__ import annotations

import json
from itertools import combinations
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
SWEEP = HERE.parent / "examples" / "metrics" / "sweep.json"
CASES = (2, 4, 6, 8)
CHECKED_AGAINST_SKFOLIO = 6


def sharpes(series: np.ndarray) -> np.ndarray:
    deviations = series.std(axis=-1, ddof=1)
    flat = deviations == 0
    means = series.mean(axis=-1)
    return np.where(flat, 0.0, means / np.where(flat, 1.0, deviations))


def skfolio_ids() -> list[list[int]]:
    cases = json.loads(SWEEP.read_text(encoding="utf-8"))["cpcv"]["cases"]
    wanted = [
        case
        for case in cases
        if case["groups"] == CHECKED_AGAINST_SKFOLIO
        and case["test_groups"] == CHECKED_AGAINST_SKFOLIO // 2
    ]
    return wanted[0]["path_ids"]


def case(series: np.ndarray, groups: int) -> dict:
    sessions = series.shape[1]
    blocks = np.array_split(np.arange(sessions), groups)
    tests = list(combinations(range(groups), groups // 2))
    tested = np.zeros((len(tests), groups), dtype=bool)
    for row, test in enumerate(tests):
        tested[row, list(test)] = True
    joins = np.cumsum(tested, axis=0) - 1
    count = int(tested.sum(axis=0)[0])
    if groups == CHECKED_AGAINST_SKFOLIO:
        ids = [
            [int(joins[row, group]) for group in test] for row, test in enumerate(tests)
        ]
        assert ids == skfolio_ids(), "the paths differ from skfolio's"
    paths = np.full((count, sessions), np.nan)
    for row, test in enumerate(tests):
        train = np.concatenate(
            [blocks[group] for group in range(groups) if group not in test]
        )
        chosen = int(np.argmax(sharpes(series[:, train])))
        for group in test:
            paths[joins[row, group], blocks[group]] = series[chosen, blocks[group]]
    assert not np.isnan(paths).any(), "a path has a session no split tested"
    found = sharpes(paths)
    return {
        "groups": groups,
        "paths": [float(value) for value in found],
        "median": float(np.median(found)),
        "spread": float(found.std(ddof=1)) if count > 1 else None,
        "below_zero": float(np.mean(found < 0)),
    }


def main() -> None:
    fixture = json.loads((HERE / "series.json").read_text(encoding="utf-8"))
    series = np.array(fixture["trials"], dtype=np.float64)
    zeroed = json.loads((HERE / "cscv.json").read_text(encoding="utf-8"))["zeroed"]
    flat = series.copy()
    for one in zeroed:
        flat[one["trial"], one["from"] : one["to"]] = 0.0
    expected = {
        "cases": [case(series, groups) for groups in CASES],
        "flat": [case(flat, groups) for groups in CASES],
    }
    path = HERE / "cpcv.json"
    path.write_text(json.dumps(expected, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
