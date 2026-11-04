import math

import numpy as np
import pytest
from arch.bootstrap import SPA, StationaryBootstrap
from scipy import stats

from ssp_worker.snooping import hansen_spa, snooping


def rng(seed=1):
    return np.random.default_rng(seed)


def matrix(winner=0.0, size=150, models=6, seed=7):
    pnl = rng(seed).normal(size=(size, models))
    pnl[:, 0] += winner
    return pnl


def plain_reality_check(pnl, block, reps, seed):
    size = len(pnl)
    means = pnl.mean(axis=0)
    seen = math.sqrt(size) * means.max()
    sampler = StationaryBootstrap(block, np.arange(size), seed=rng(seed))
    draws = []
    for (index,), _ in sampler.bootstrap(reps):
        draws.append(math.sqrt(size) * (pnl[index].mean(axis=0) - means).max())
    return float((np.array(draws) > seen).mean())


def test_the_reality_check_is_white_s_statistic_by_hand():
    pnl = matrix(0.15)
    pnl[:, 1] *= 6
    found = snooping(pnl, 2000, rng(1))
    expected = plain_reality_check(pnl, found.block, 2000, 2)
    assert found.reality_check == pytest.approx(expected, abs=0.03)


def test_with_one_trial_spa_is_the_one_sided_normal_p_value():
    pnl = rng(11).normal(size=(2000, 1)) + 0.03
    found = hansen_spa(pnl, 1, 4000, rng(12))
    t = math.sqrt(2000) * pnl.mean() / pnl.std(ddof=1)
    assert found[2] == pytest.approx(stats.norm.sf(t), abs=0.02)


def test_a_noisy_trial_cannot_hide_a_real_edge_from_spa_as_it_does_from_arch_s():
    pnl = rng(13).normal(size=(250, 3)) * [0.2, 25.0, 25.0]
    pnl[:, 0] += 0.06
    found = hansen_spa(pnl, 1, 2000, rng(14))
    raw = SPA(np.zeros(250), -pnl, block_size=1, reps=2000, seed=rng(14))
    raw.compute()
    assert found[1] < 0.05
    assert raw.pvalues["consistent"] > 0.2


def test_trials_that_all_lose_are_no_evidence_at_all():
    pnl = rng(17).normal(size=(200, 3)) - 1.0
    assert hansen_spa(pnl, 1, 300, rng(18))[:3] == (1.0, 1.0, 1.0)


def test_a_hopeless_trial_stops_diluting_consistent_and_still_dilutes_upper():
    edge = rng(19).normal(size=(400, 1)) + 0.05
    alone = hansen_spa(edge, 1, 3000, rng(20))
    hopeless = rng(21).normal(size=(400, 8)) - 3.0
    found = hansen_spa(np.column_stack([edge, hopeless]), 1, 3000, rng(20))
    assert found[1] == pytest.approx(alone[1], abs=0.03)
    assert found[2] > found[1] + 0.05


def test_a_trial_just_under_zero_separates_lower_from_consistent():
    edge = rng(22).normal(size=(400, 1)) + 0.05
    close = rng(23).normal(size=(400, 6)) - 0.02
    found = hansen_spa(np.column_stack([edge, close]), 1, 3000, rng(24))
    assert found[0] + 0.02 < found[1]


def test_a_flat_trial_stays_in_the_statistic_read_as_zero():
    pnl = rng(15).normal(size=(200, 2))
    pnl[:, 1] = 0.0
    found = hansen_spa(pnl, 1, 200, rng(16))
    assert found.flat == [1]
    alone = hansen_spa(pnl[:, :1], 1, 200, rng(16))
    assert found[:3] == alone[:3]


def test_a_constant_trial_reads_as_zero_not_as_an_endless_ratio():
    pnl = rng(25).normal(size=(200, 2))
    pnl[:, 1] = 5.0
    found = hansen_spa(pnl, 1, 200, rng(26))
    assert found.flat == [1]
    assert found[:3] == hansen_spa(pnl[:, :1], 1, 200, rng(26))[:3]


def test_when_every_trial_is_flat_there_is_no_evidence_and_no_failure():
    found = hansen_spa(np.zeros((50, 3)), 1, 50, rng(17))
    assert found[:3] == (1.0, 1.0, 1.0)
    assert found.flat == [0, 1, 2]


def test_noise_finds_nothing_superior_and_keeps_every_trial_in_the_set():
    found = snooping(matrix(), 500, rng())
    assert found.spa_consistent > 0.05
    assert found.superior == []
    assert len(found.confidence_set) >= 5


def test_a_real_edge_is_named_superior_and_alone_stays_in_the_set():
    found = snooping(matrix(1.0), 500, rng())
    assert found.spa_consistent < 0.05
    assert found.reality_check < 0.05
    assert found.superior == [0]
    assert 0 in found.confidence_set


def test_the_p_values_order_lower_consistent_upper():
    found = snooping(matrix(0.1), 500, rng())
    assert found.spa_lower <= found.spa_consistent <= found.spa_upper


def test_the_same_seed_gives_the_same_snooping():
    pnl = matrix(0.1)
    assert snooping(pnl, 200, rng(3)) == snooping(pnl, 200, rng(3))
