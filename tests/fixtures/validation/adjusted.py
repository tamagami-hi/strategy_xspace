"""Write adjusted.json: adjusted p-values from statsmodels' multipletests.

Run from the repository root, with the worker's environment:

    python/.venv/bin/python tests/fixtures/validation/adjusted.py

The Rust module works the adjustments out from their formulas; these values
come from the library the validation reference names, so the tests compare two
implementations. `harvey_liu` is Harvey and Liu's (2015) worked example.
"""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np
from statsmodels.stats.multitest import multipletests

HERE = Path(__file__).resolve().parent
METHODS = {
    "bonferroni": "bonferroni",
    "holm": "holm",
    "benjamini_hochberg": "fdr_bh",
    "benjamini_yekutieli": "fdr_by",
}
SEED = 20261104


def cases() -> dict[str, list[float]]:
    drawn = np.random.default_rng(SEED).uniform(size=200) ** 3
    return {
        "harvey_liu": [0.005, 0.009, 0.0128, 0.0135, 0.045, 0.06],
        "unsorted_with_ties": [0.3, 0.01, 0.04, 0.01, 1.0, 0.0, 0.04, 0.7],
        "one": [0.03],
        "two_hundred": [float(p) for p in drawn],
    }


def adjusted(p_values: list[float]) -> dict[str, list[float]]:
    return {
        name: [float(p) for p in multipletests(p_values, method=method)[1]]
        for name, method in METHODS.items()
    }


def main() -> None:
    fixture = {
        name: {"p_values": p_values, "adjusted": adjusted(p_values)}
        for name, p_values in cases().items()
    }
    path = HERE / "adjusted.json"
    path.write_text(json.dumps(fixture, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
