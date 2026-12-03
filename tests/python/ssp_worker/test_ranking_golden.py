import json
from dataclasses import replace
from pathlib import Path

from builders import scored, trial_of

from ssp_worker.trials import COUNTS_TRADES, MINIMISED, SHARPE_KEYS, ranked

GOLDEN = Path(__file__).parents[2] / "fixtures" / "ranking" / "family.json"


def golden() -> dict:
    return json.loads(GOLDEN.read_text())


def trial_from(case: dict, trial: dict):
    never = trial.get("never_traded") is True
    nets = [0, 0, 0] if never else [5_000, -2_500, 10_000]
    built = trial_of(trial["index"], nets)
    metrics = scored(case["objective"], trial["value"])
    if trial.get("positions") is True:
        metrics["trades_counted"] = "positions"
    return replace(built, metrics=metrics)


def test_every_golden_family_ranks_as_the_engine_ranks_it():
    for case in golden()["cases"]:
        trials = [trial_from(case, trial) for trial in case["trials"]]
        order = [trial.index for trial in ranked(trials, case["objective"])]
        assert order == case["ranked"], case["name"]


def test_the_worker_s_lists_are_the_golden_s():
    found = golden()
    assert sorted(COUNTS_TRADES) == sorted(found["counts_trades"])
    assert sorted(MINIMISED) == sorted(found["minimised"])
    assert sorted(SHARPE_KEYS) == sorted(found["zero_when_never_traded"])
