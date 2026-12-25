import math

import numpy as np
import pytest
from builders import daily_view, day_row, session_dates, view_of

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.dependence import ANALYSIS, compute
from ssp_worker.inputs import read_view
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
Z = 1.959963984540054
AFTER_LOSS = "dependence.loss_after_loss"
AFTER_WIN = "dependence.loss_after_win"
DIFFERENCE = "dependence.loss_follows_loss"


def wilson(losses, days):
    share = losses / days
    centre = (share + Z**2 / (2 * days)) / (1 + Z**2 / days)
    half = Z * math.sqrt(share * (1 - share) / days + Z**2 / (4 * days**2))
    half /= 1 + Z**2 / days
    return centre - half, centre + half


def newcombe(first, second):
    (k1, n1), (k2, n2) = first, second
    (l1, u1), (l2, u2) = wilson(k1, n1), wilson(k2, n2)
    p1, p2 = k1 / n1, k2 / n2
    lower = p1 - p2 - math.sqrt((p1 - l1) ** 2 + (u2 - p2) ** 2)
    upper = p1 - p2 + math.sqrt((u1 - p1) ** 2 + (p2 - l2) ** 2)
    return lower, upper


def test_the_fixture_s_traded_days_worked_by_hand(folder):
    items = compute(read_view(folder), NONE, {}).items
    loss, win, gap = items[AFTER_LOSS], items[AFTER_WIN], items[DIFFERENCE]
    assert (loss["value"], loss["n"]) == (0.0, 2)
    assert (loss["params"]["losses"], loss["params"]["days"]) == (0, 2)
    assert loss["ci"] == pytest.approx(wilson(0, 2), abs=1e-12)
    assert (win["value"], win["n"]) == (pytest.approx(2 / 3), 3)
    assert win["ci"] == pytest.approx(wilson(2, 3), abs=1e-12)
    assert gap["value"] == pytest.approx(-2 / 3)
    assert gap["ci"] == pytest.approx(newcombe((0, 2), (2, 3)), abs=1e-12)
    assert gap["n"] == 5


def test_losses_that_come_in_runs_raise_the_share_after_a_loss():
    nets = [-1, -1, -1, 5, 5, 5, -1, -1, 5, 5, -1, -1, -1, 5]
    items = compute(daily_view(nets), NONE, {}).items
    assert (items[AFTER_LOSS]["value"], items[AFTER_LOSS]["n"]) == (5 / 8, 8)
    assert (items[AFTER_WIN]["value"], items[AFTER_WIN]["n"]) == (2 / 5, 5)
    assert items[DIFFERENCE]["value"] == pytest.approx(5 / 8 - 2 / 5)


def test_a_day_with_no_trade_or_a_removed_day_is_skipped_not_counted():
    when = session_dates(5)
    rows = [
        day_row(when[0], -10),
        day_row(when[1], 0),
        day_row(when[2], 40, status="filtered", kept=False, removed_by="vix"),
        day_row(when[3], -20),
        day_row(when[4], 30),
    ]
    items = compute(view_of(rows), NONE, {}).items
    assert (items[AFTER_LOSS]["value"], items[AFTER_LOSS]["n"]) == (0.5, 2)
    assert items[AFTER_WIN]["value"] is None


def test_a_side_with_no_next_day_is_unknown_with_its_reason():
    items = compute(daily_view([5, 5, -1]), NONE, {}).items
    assert items[AFTER_LOSS]["value"] is None
    assert items[AFTER_LOSS]["params"]["reason"] == (
        "no losing day is followed by a traded day"
    )
    assert items[AFTER_WIN]["value"] == 0.5
    assert items[DIFFERENCE]["params"]["reason"] == (
        "no losing day is followed by a traded day"
    )
    items = compute(daily_view([-1, -1, 5]), NONE, {}).items
    assert items[AFTER_WIN]["params"]["reason"] == (
        "no winning day is followed by a traded day"
    )


def test_an_unknown_day_leaves_every_item_unknown():
    when = session_dates(6)
    rows = [day_row(day, 100 - 50 * (index % 2)) for index, day in enumerate(when)]
    rows[3] = day_row(when[3], None, net_pnl=None)
    output = compute(view_of(rows), NONE, {})
    assert {item["value"] for item in output.items.values()} == {None}
    reasons = {item["params"]["reason"] for item in output.items.values()}
    assert reasons == {"a day of unknown P&L"}
    assert output.tables == {} and output.figures == {}


def test_the_table_and_the_figure_show_both_sides_with_their_counts():
    nets = [-1, -1, -1, 5, 5, 5, -1, -1, 5, 5, -1, -1, -1, 5]
    output = compute(daily_view(nets), NONE, {})
    rows = output.tables["dependence_follows"].to_pylist()
    assert [(row["after"], row["days"], row["losses"]) for row in rows] == [
        ("loss", 8, 5),
        ("win", 5, 2),
    ]
    (bars,) = figure_spec(output.figures["dependence_follows"])["data"]
    assert bars["text"] == ["5 of 8 days", "2 of 5 days"]


def test_its_words_say_the_days_are_the_traded_ones():
    output = compute(daily_view([-1, 5, 0, -1, 5, 5, -1, 5]), NONE, {})
    layout = figure_spec(output.figures["dependence_follows"])["layout"]
    assert layout["xaxis"]["title"]["text"] == "the traded day before"
    assert layout["yaxis"]["title"]["text"] == "% of the next traded days that lost"


def test_the_autocorrelation_tests_are_no_longer_written():
    assert ANALYSIS.items == (AFTER_LOSS, AFTER_WIN, DIFFERENCE)
    assert ANALYSIS.tables == ("dependence_follows",)
    assert ANALYSIS.figures == ("dependence_follows",)
