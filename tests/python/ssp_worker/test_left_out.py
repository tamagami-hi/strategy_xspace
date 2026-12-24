from types import SimpleNamespace

from ssp_worker.left_out import left_out_label, of_sweep

UNPRICED = "2 positions left out: an exit had no price"
ACROSS = "1 position left out: held across a split or bonus"


def test_a_view_s_label_gives_both_causes_and_none_where_it_has_neither():
    said = {"labels": [UNPRICED, "excl. brokerage", ACROSS]}
    assert left_out_label(said) == f"{UNPRICED}; {ACROSS}"
    assert left_out_label({"labels": [ACROSS]}) == ACROSS
    assert left_out_label({"labels": ["excl. brokerage"]}) is None


def test_a_sweep_counts_its_trials_by_each_cause():
    labels = [[UNPRICED], [UNPRICED, ACROSS], []]
    trials = [SimpleNamespace(metrics={"labels": each}) for each in labels]
    assert of_sweep(SimpleNamespace(trials=trials)) == (
        "2 of 3 trials have positions left out: an exit had no price; "
        "1 of 3 trials has positions left out: held across a split or bonus"
    )
