from datetime import date, timedelta

import numpy as np

from ssp_worker.split_half import FEWEST, halves, split_day, verdict

START = date(2026, 10, 1)


def days(count):
    return [START + timedelta(days=place) for place in range(count)]


def test_the_second_half_starts_at_the_middle_of_the_run_s_days():
    found = days(5)
    assert split_day(found + found[:2]) == found[2]
    assert split_day(days(4)) == START + timedelta(days=2)
    assert split_day([START, START]) is None


def test_a_bucket_s_sign_holds_when_both_halves_lean_the_same_way():
    run = days(2 * FEWEST)
    values = [10.0] * FEWEST + [30.0] * FEWEST
    found = halves(values, run, split_day(run))
    assert found == {
        "first_half_count": FEWEST,
        "first_half_mean": 10.0,
        "second_half_count": FEWEST,
        "second_half_mean": 30.0,
        "sign_holds_in_halves": True,
    }


def test_a_bucket_that_wins_early_and_loses_late_flips():
    run = days(2 * FEWEST)
    values = [10.0] * FEWEST + [-30.0] * FEWEST
    assert halves(values, run, split_day(run))["sign_holds_in_halves"] is False


def test_a_mean_of_zero_holds_no_sign():
    run = days(2 * FEWEST)
    values = [0.0] * FEWEST + [5.0] * FEWEST
    assert halves(values, run, split_day(run))["sign_holds_in_halves"] is False


def test_too_few_positions_in_a_half_stay_unknown():
    run = days(2 * FEWEST)
    values = [10.0] * (FEWEST - 1) + [10.0] * (FEWEST + 1)
    chosen = run[1:]
    found = halves(values[1:], chosen, split_day(run))
    assert found["first_half_count"] == FEWEST - 1
    assert found["sign_holds_in_halves"] is None


def test_an_unknown_p_and_l_counts_in_neither_half():
    run = days(2 * FEWEST)
    values = [np.nan] + [10.0] * (2 * FEWEST - 1)
    found = halves(values, run, split_day(run))
    assert found["first_half_count"] == FEWEST - 1
    assert found["sign_holds_in_halves"] is None


def test_a_run_of_one_day_has_no_halves():
    found = halves([10.0] * 6, [START] * 6, None)
    assert found["sign_holds_in_halves"] is None
    assert found["second_half_count"] == 0


def test_the_verdict_reads_in_words():
    assert verdict(True) == "holds in both halves of the run"
    assert verdict(False) == "differs between the halves of the run"
    assert verdict(None) == "too few to compare the halves of the run"
