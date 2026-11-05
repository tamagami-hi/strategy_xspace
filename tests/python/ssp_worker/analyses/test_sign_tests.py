import itertools

import numpy as np
import pytest
from builders import (
    daily_view,
    day_row,
    fixed_series,
    session_dates,
    trade_row,
    view_of,
)
from scipy import stats

from ssp_worker.analyses import ANALYSES, FULL, RUN_KINDS
from ssp_worker.analyses.base import Seeded

NAME = "sign_tests"
WILCOXON = f"{NAME}.wilcoxon"
WIN_RATE = f"{NAME}.win_rate"
NONE = Seeded("1", None)
TOO_FEW = "fewer than 2 kept days"
DAYS = session_dates(6)


def items_of(view) -> dict:
    analysis = ANALYSES.get(NAME)
    assert analysis is not None, f"{NAME} is not built"
    return analysis.compute(view, NONE, {}).items


def trades_of_nets(nets) -> list:
    return [
        trade_row(DAYS[0], net, trade_id=place + 1) for place, net in enumerate(nets)
    ]


def with_trades(nets):
    return view_of([day_row(DAYS[0], sum(nets))], trades_of_nets(nets))


def ranks_of(values) -> list[float]:
    sizes = sorted(abs(value) for value in values)
    return [
        sum(place + 1 for place, size in enumerate(sizes) if size == abs(value))
        / sizes.count(abs(value))
        for value in values
    ]


def every_assignment_p(values) -> float:
    ranks = ranks_of(values)
    seen = sum(rank for rank, value in zip(ranks, values) if value > 0)
    sums = [
        sum(rank for rank, up in zip(ranks, signs) if up)
        for signs in itertools.product((True, False), repeat=len(values))
    ]
    return sum(total >= seen for total in sums) / len(sums)


def test_the_signed_rank_p_value_is_the_one_worked_by_hand():
    found = items_of(daily_view([3, -1, 2, 5, -4]))[WILCOXON]
    assert found["value"] == pytest.approx(10 / 32)
    assert found["params"]["statistic"] == 10.0
    assert found["n"] == 5
    assert found["unit"] == "p-value"
    assert found["seed"] is None


def test_tied_days_are_ranked_at_their_mean_over_every_assignment():
    values = [3, -3, 2, 5, -4]
    found = items_of(daily_view(values))[WILCOXON]
    assert found["params"]["statistic"] == 8.5
    assert found["value"] == pytest.approx(every_assignment_p(values)) == 14 / 32
    assert found["params"]["exact"] is True


def test_flat_days_are_dropped_and_counted():
    found = items_of(daily_view([0, 3, 0, -1, 2, 5, -4]))[WILCOXON]
    assert found["value"] == pytest.approx(10 / 32)
    assert found["n"] == 7
    assert found["params"]["zeros_dropped"] == 2


def test_a_long_series_agrees_with_the_normal_approximation_worked_by_hand():
    nets = fixed_series()["daily_pnl"]
    moved = [net for net in nets if net != 0]
    assert len(moved) > 50
    ranks = stats.rankdata(np.abs(moved))
    seen = ranks[np.array(moved) > 0].sum()
    size = len(moved)
    ties = np.unique(ranks, return_counts=True)[1]
    variance = size * (size + 1) * (2 * size + 1) / 24
    variance -= (ties**3 - ties).sum() / 48
    z = (seen - size * (size + 1) / 4) / np.sqrt(variance)
    found = items_of(daily_view(nets))[WILCOXON]
    assert found["value"] == pytest.approx(stats.norm.sf(z))
    assert found["params"]["exact"] is False


def spread_days(count):
    return [(day + 1) * (-1 if day % 3 == 0 else 1) for day in range(count)]


def tied_days(count):
    return [(day // 2 + 1) * (-1 if day % 3 == 0 else 1) for day in range(count)]


@pytest.mark.parametrize(
    "nets, exact",
    [
        (spread_days(50), True),
        (spread_days(51), False),
        (tied_days(13), True),
        (tied_days(14), False),
    ],
    ids=["50 untied", "51 untied", "13 tied", "14 tied"],
)
def test_exact_says_what_was_computed(nets, exact):
    found = items_of(daily_view(nets))[WILCOXON]
    assert found["params"]["exact"] is exact
    method = "auto" if exact else "asymptotic"
    moved = np.array(nets, dtype=np.float64)
    expected = stats.wilcoxon(moved, alternative="greater", method=method).pvalue
    assert found["value"] == pytest.approx(expected)


def test_thirteen_tied_days_are_counted_over_every_assignment():
    nets = tied_days(13)
    found = items_of(daily_view(nets))[WILCOXON]
    assert found["value"] == pytest.approx(every_assignment_p(nets))


def test_the_same_view_gives_the_same_p_value():
    view = daily_view(tied_days(13))
    assert items_of(view) == items_of(view)


def test_only_the_kept_days_are_ranked():
    rows = [
        day_row(DAYS[0], 3),
        day_row(DAYS[1], 900, status="filtered", kept=False, removed_by="vix"),
        day_row(DAYS[2], -1),
        day_row(DAYS[3], 0, status="no_data", kept=False),
        day_row(DAYS[4], 2),
    ]
    found = items_of(view_of(rows))[WILCOXON]
    assert found["n"] == 3
    assert found["value"] == pytest.approx(every_assignment_p([3, -1, 2]))


def test_the_test_says_it_is_not_of_the_mean():
    params = items_of(daily_view([3, -1, 2]))[WILCOXON]["params"]
    assert params["alternative"] == "greater"
    assert "pseudo-median" in params["reading"]


@pytest.mark.parametrize(
    "nets, reason",
    [
        ([], TOO_FEW),
        ([500], TOO_FEW),
        ([0, 0, 0], "every kept day is flat"),
        ([0, 0, 500], "fewer than 2 days that are not flat"),
    ],
    ids=["no day", "one day", "all flat", "one day moved"],
)
def test_a_series_with_nothing_to_rank_says_why(nets, reason):
    found = items_of(daily_view(nets))[WILCOXON]
    assert (found["value"], found["n"]) == (None, len(nets))
    assert found["params"].get("reason") == reason


def test_an_unknown_day_says_why_rather_than_ranking_around_it():
    rows = [
        day_row(DAYS[0], 5),
        day_row(DAYS[1], 3),
        day_row(DAYS[2], None, net_pnl=None),
    ]
    found = items_of(view_of(rows))[WILCOXON]
    assert found["value"] is None
    assert found["params"].get("reason") == "a day of unknown P&L"


def test_the_win_rate_p_value_is_the_one_worked_by_hand():
    found = items_of(with_trades([5] * 7 + [-5] * 3))[WIN_RATE]
    assert found["value"] == pytest.approx(176 / 1024)
    assert (found["params"]["wins"], found["params"]["losses"]) == (7, 3)
    assert found["params"]["p0"] == 0.5
    assert found["n"] == 10
    assert found["unit"] == "p-value"
    assert found["seed"] is None


def test_the_win_rate_agrees_with_scipy_on_the_fixed_series():
    nets = [net for net in fixed_series()["daily_pnl"] if net != 0]
    found = items_of(with_trades(nets))[WIN_RATE]
    wins = sum(net > 0 for net in nets)
    expected = stats.binomtest(wins, len(nets), 0.5, alternative="greater").pvalue
    assert found["value"] == pytest.approx(expected)


def test_a_flat_trade_counts_in_neither_side():
    found = items_of(with_trades([5] * 7 + [-5] * 3 + [0, 0]))[WIN_RATE]
    assert found["value"] == pytest.approx(176 / 1024)
    assert found["n"] == 12
    assert found["params"]["zeros_dropped"] == 2


def test_the_test_says_an_even_chance_is_not_profit():
    params = items_of(with_trades([5, -5]))[WIN_RATE]["params"]
    assert params["alternative"] == "greater"
    assert "not profit" in params["reading"]


@pytest.mark.parametrize(
    "nets, reason",
    [([], "no trades"), ([0, 0], "every trade is flat")],
    ids=["no trades", "all flat"],
)
def test_trades_with_nothing_to_count_say_why(nets, reason):
    found = items_of(with_trades(nets))[WIN_RATE]
    assert (found["value"], found["n"]) == (None, len(nets))
    assert found["params"].get("reason") == reason


def test_an_unknown_trade_says_why():
    rows = [trade_row(DAYS[0], 5), trade_row(DAYS[0], 0, trade_id=2, net_pnl=None)]
    found = items_of(view_of([day_row(DAYS[0], 5)], rows))[WIN_RATE]
    assert found["value"] is None
    assert found["params"].get("reason") == "a trade of unknown P&L"


def test_neither_needs_the_other_to_answer():
    items = items_of(daily_view([0, 0, 0]))
    assert items[WILCOXON]["value"] is None
    assert items[WIN_RATE]["value"] is None
    items = items_of(with_trades([5, -5, 5]))
    assert items[WILCOXON]["value"] is None
    assert items[WIN_RATE]["value"] is not None


def test_a_full_analysis_and_a_validation_run_it():
    assert NAME in FULL
    assert NAME in RUN_KINDS["validation"]
