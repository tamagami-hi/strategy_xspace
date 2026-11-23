from dataclasses import replace

import numpy as np
import pyarrow as pa
from builders import record_of, session_dates, trial_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.pair import DIFFERENCE, compute
from ssp_worker.compare_inputs import CompareView

NONE = Seeded("1", np.random.default_rng(1))
RNG = np.random.default_rng(9)
DAYS = 60
CAPITAL = 50_000_000


def nets(scale: float) -> list[int]:
    return (RNG.normal(size=DAYS) * scale + scale / 4).round().tolist()


def compared(first=None, second=None):
    one = trial_of(0, first or nets(1000), record=record_of(capital=CAPITAL))
    other = trial_of(1, second or nets(2000), record=record_of(capital=CAPITAL))
    return CompareView((one, other), {})


def found(view, parameters=None):
    return compute(view, NONE, {"reps": 99} | (parameters or {})).items[DIFFERENCE]


def test_two_runs_give_the_first_s_sharpe_less_the_second_s_with_its_interval():
    view = compared()
    item = found(view)
    assert item["n"] == DAYS
    assert item["value"] is not None
    assert item["ci"][0] < item["value"] < item["ci"][1]
    assert item["params"]["compared"] == ["run-0", "run-1"]
    assert 0 <= item["params"]["p_value"] <= 1
    assert item["seed"] == "1"


def test_the_days_only_one_run_has_are_counted_and_left_out():
    first = trial_of(0, nets(1000), record=record_of(capital=CAPITAL))
    later = trial_of(
        1,
        nets(2000)[:50],
        record=record_of(capital=CAPITAL),
        start=session_dates(DAYS)[20],
    )
    item = found(CompareView((first, later), {}))
    assert item["n"] == 40
    assert item["params"]["days_not_shared"] == [20, 10]


def test_two_runs_on_the_same_days_leave_none_out():
    assert found(compared())["params"]["days_not_shared"] == [0, 0]


def test_the_same_seed_gives_the_same_answer():
    view = compared()
    first = compute(view, Seeded("1", np.random.default_rng(1)), {"reps": 99})
    again = compute(view, Seeded("1", np.random.default_rng(1)), {"reps": 99})
    assert first.items == again.items


def test_two_runs_that_made_the_same_days_have_no_difference_to_test():
    same = nets(1000)
    item = found(compared(same, same))
    assert item["value"] is None
    assert item["params"]["reason"] == "the two runs made the same days"


def test_a_day_of_unknown_p_and_l_leaves_the_comparison_unknown():
    view = compared()
    days = view.runs[0].daily
    column = days.schema.get_field_index("net_pnl")
    nets_with_a_gap = [None] + days.column("net_pnl").to_pylist()[1:]
    unknown = days.set_column(column, "net_pnl", pa.array(nets_with_a_gap, pa.int64()))
    held = CompareView((replace(view.runs[0], daily=unknown), view.runs[1]), {})
    item = found(held)
    assert item["value"] is None
    assert item["params"]["reason"] == "runs ['run-0'] have an unknown day"


def test_a_run_with_no_capital_needs_it():
    view = compared()
    bare = replace(view.runs[1], record=record_of(capital=None))
    item = found(CompareView((view.runs[0], bare), {}))
    assert item["value"] is None
    assert item["needs"] == "capital"


def test_too_few_shared_days_are_unknown_and_say_so():
    item = found(compared(nets(1000)[:5], nets(2000)[:5]))
    assert item["value"] is None
    assert item["params"]["reason"] == "fewer than 11 shared days: 5"


def test_a_run_that_does_not_vary_is_named():
    item = found(compared(nets(1000), [500] * DAYS))
    assert item["value"] is None
    assert item["params"]["reason"] == "run-1 does not vary over the shared days"


def test_a_comparison_whose_error_cannot_be_measured_says_so(monkeypatch):
    monkeypatch.setattr("ssp_worker.comparison.error_of", lambda *given: 0.0)
    item = found(compared())
    assert item["value"] is None
    assert item["params"]["reason"] == (
        "the standard error of the difference cannot be measured on these days"
    )
