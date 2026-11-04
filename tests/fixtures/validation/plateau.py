"""Write plateau.json: the neighbourhood of a sweep's best cell, from NumPy slices.

Run from the repository root, with the worker's environment:

    python/.venv/bin/python tests/fixtures/validation/plateau.py

The validation reference's neighbourhood is one grid step either way in each
parameter: here a slice of the grid around the chosen cell, its own cell masked
out, so nothing here tests distances as the Rust does. A cell no trial reached
(a random sweep's) is NaN. The figures are the median of the neighbours over
the best cell's value (numpy.median), the share of neighbours with a positive
P&L and the worst neighbour by the objective's direction.
"""

from __future__ import annotations

import itertools
import json
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
SEED = 20261105
MAXIMISE, MINIMISE = "maximise", "minimise"


def neighbours(grid: np.ndarray, at: tuple[int, ...]) -> tuple[np.ndarray, int]:
    window = tuple(slice(max(place - 1, 0), place + 2) for place in at)
    held = np.array(grid[window], dtype=np.float64)
    centre = tuple(min(place, 1) for place in at)
    held[centre] = np.nan
    possible = held.size - 1
    return held[~np.isnan(held)], possible


def case(name: str, objective: np.ndarray, net: np.ndarray, direction: str) -> dict:
    best_of = np.nanargmax if direction == MAXIMISE else np.nanargmin
    at = np.unravel_index(best_of(objective), objective.shape)
    at = tuple(int(place) for place in at)
    found, possible = neighbours(objective, at)
    pnl, _ = neighbours(net, at)
    worst = found.min() if direction == MAXIMISE else found.max()
    cells = [
        {
            "coordinates": list(place),
            "objective": float(objective[place]),
            "net_pnl": float(net[place]),
        }
        for place in itertools.product(*(range(size) for size in objective.shape))
        if not np.isnan(objective[place])
    ]
    return {
        "name": name,
        "direction": direction,
        "steps": list(objective.shape),
        "best": cells.index(next(c for c in cells if c["coordinates"] == list(at))),
        "cells": cells,
        "plateau": {
            "value": float(objective[at]),
            "neighbours": int(found.size),
            "possible": possible,
            "median": float(np.median(found)),
            "median_ratio": float(np.median(found) / objective[at]),
            "positive_share": float(np.mean(pnl > 0)),
            "worst": float(worst),
        },
    }


def main() -> None:
    rng = np.random.default_rng(SEED)
    hill = np.add.outer(-np.abs(np.arange(7) - 3.0), -np.abs(np.arange(5) - 2.0))
    peak = rng.normal(0.0, 1.0, (6, 6))
    peak[0, 5] = 40.0
    holes = rng.normal(5.0, 2.0, (5, 5))
    holes[rng.uniform(size=(5, 5)) < 0.4] = np.nan
    holes[2, 2] = 30.0
    cube = rng.normal(1.0, 1.0, (4, 3, 3))
    expected = [
        case("hill", hill + 10.0, hill + 8.0, MAXIMISE),
        case("corner_peak", peak, peak, MAXIMISE),
        case("random_sweep", holes, holes - 5.0, MAXIMISE),
        case("minimised", cube + 5.0, cube, MINIMISE),
    ]
    path = HERE / "plateau.json"
    path.write_text(json.dumps(expected, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
