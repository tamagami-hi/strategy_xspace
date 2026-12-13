from ssp_worker.analyses import ANALYSES, FULL, RUN_KINDS, SWEEP_FULL
from ssp_worker.analyses.snooped import ANALYSIS as SNOOPING

MISLEADING = ("permutation", "sign_tests", "sharpe_difference")


def test_no_size_is_advised_from_the_trades_as_they_came():
    assert "sizing" not in ANALYSES and "sizing" not in FULL


def test_the_tests_that_call_a_premium_seller_significant_are_not_run():
    assert [name for name in MISLEADING if name in ANALYSES] == []
    assert [name for name in MISLEADING if name in FULL + SWEEP_FULL] == []


def test_a_sweep_s_snooping_keeps_spa_and_the_confidence_set_alone():
    assert SNOOPING.items == ("snooping.spa", "snooping.mcs")
    assert SNOOPING.tables == ("snooping",)


def test_a_run_s_validation_is_the_bootstrap_and_the_monte_carlo():
    assert RUN_KINDS["validation"] == ("bootstrap", "montecarlo")


def test_a_run_s_regimes_holds_the_volatility_thirds_beside_the_labels_and_breaks():
    assert RUN_KINDS["regimes"] == ("conditioning", "conditional", "breaks")
