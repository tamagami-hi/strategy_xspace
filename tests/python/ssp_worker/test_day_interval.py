from datetime import date
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import pytest
from scipy import stats

import ssp_worker
from ssp_worker.analyses.decisions.stats import grouped
from ssp_worker.mean_interval import day_difference, day_interval

DAYS = [date(2026, 10, day) for day in range(12, 20)]
PLAIN = "mean_interval("
PER_DAY = {"conditional.py", "costs.py", "mean_interval.py"}


def test_one_position_a_day_gives_the_student_interval():
    mean, low, high = day_interval(np.array([100.0, 300.0, 200.0]), DAYS[:3])
    half = 4.302652729 * 100.0 / 3**0.5
    assert mean == 200.0
    assert (low, high) == (
        pytest.approx(200.0 - half, rel=1e-9),
        pytest.approx(200.0 + half, rel=1e-9),
    )


def test_positions_of_one_day_count_as_one_draw():
    values = np.array([100.0, 100.0, -100.0, -100.0])
    mean, low, high = day_interval(values, [DAYS[0], DAYS[0], DAYS[1], DAYS[1]])
    half = stats.t.ppf(0.975, 1) * 100.0
    assert mean == 0.0
    assert (low, high) == (pytest.approx(-half), pytest.approx(half))
    independent = stats.t.ppf(0.975, 3) * values.std(ddof=1) / 2
    assert high > independent


def test_one_day_gives_a_mean_and_no_interval():
    values = np.array([100.0, 300.0])
    assert day_interval(values, [DAYS[0], DAYS[0]]) == (200.0, None, None)


def test_an_unknown_value_or_none_leaves_it_unknown():
    assert day_interval(np.array([1.0, np.nan]), DAYS[:2]) == (None, None, None)
    assert day_interval(np.array([]), []) == (None, None, None)


def test_a_difference_of_means_takes_each_side_s_days():
    first, second = np.array([1.0, 2.0, 3.0]), np.array([0.0, 0.0, 1.0, 1.0])
    value, low, high = day_difference(
        first, DAYS[:3], second, [DAYS[3], DAYS[3], DAYS[4], DAYS[4]]
    )
    left = first.var(ddof=1) / 3
    right = 2 / 1 * (1.0**2 + 1.0**2) / 16
    freedom = (left + right) ** 2 / (left**2 / 2 + right**2 / 1)
    half = stats.t.ppf(0.975, freedom) * (left + right) ** 0.5
    assert value == 1.5
    assert (low, high) == (pytest.approx(1.5 - half), pytest.approx(1.5 + half))
    single = day_difference(first[:1], DAYS[:1], second[:2], DAYS[3:5])
    assert single == (1.0, None, None)


def test_a_bucket_s_interval_clusters_its_positions_by_their_entry_day():
    held = [SimpleNamespace(entry_date=day) for day in (DAYS[0], DAYS[0], DAYS[1])]
    rows = grouped({}, ["a", "a", "a"], held, [100.0, 100.0, -200.0])
    assert (rows[0]["positions"], rows[0]["days"]) == (3, 2)
    assert rows[0]["low"] == pytest.approx(
        day_interval(np.array([100.0, 100.0, -200.0]), [DAYS[0], DAYS[0], DAYS[1]])[1]
    )


def test_only_a_series_of_days_takes_the_plain_interval():
    root = Path(ssp_worker.__file__).parent
    found = {
        path.name
        for path in root.rglob("*.py")
        if PLAIN in path.read_text() and path.name not in PER_DAY
    }
    assert found == set()
