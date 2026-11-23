import numpy as np
import pytest
from builders import sweep_of, trial_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.best_two import BEST_TWO, compute

RNG = np.random.default_rng(9)
MOVING = (RNG.normal(size=40) * 1000).round().tolist()


def reason_of(*series):
    trials = [
        trial_of(index, nets, score=100.0 - index) for index, nets in enumerate(series)
    ]
    seeded = Seeded("1", np.random.default_rng(1))
    found = compute(sweep_of(trials), seeded, {"reps": 99}).items[BEST_TWO]
    assert found["value"] is None
    return found["params"]["reason"]


@pytest.mark.parametrize(
    ("first", "second", "reason"),
    [
        (MOVING[:5], MOVING[5:10], "fewer than 11 shared days: 5"),
        ([500] * 40, MOVING, "trial 0 does not vary over the shared days"),
        (MOVING, [500] * 40, "trial 1 does not vary over the shared days"),
    ],
    ids=["too few days", "a flat best", "a flat second"],
)
def test_two_trials_that_cannot_be_compared_say_which_reason(first, second, reason):
    assert reason_of(first, second) == reason


def test_a_comparison_whose_error_cannot_be_measured_says_so(monkeypatch):
    monkeypatch.setattr("ssp_worker.comparison.error_of", lambda *given: 0.0)
    assert reason_of(MOVING, MOVING[::-1]) == (
        "the standard error of the difference cannot be measured on these days"
    )
