import pytest
from builders import day_row, view_of
from margin_rows import FIRST, FIRST_DAY, NONE, SECOND, SECOND_DAY, UNREAD, computed, of

from ssp_worker.analyses.margin import FIGURES, compute
from ssp_worker.analyses.margin_known import (
    KNOWN,
    KNOWN_PEAK,
    KNOWN_RETURN,
    KNOWN_SHARE,
    NO_KNOWN_DAY,
)

NEEDS_NET = "every day's net P&L"
LEFT_OUT = "over 1 of 2 held days, leaving out 2026-11-05"
WHOLE_NET = (
    "the view's whole net P&L over the peak margin of 1 of 2 held days, leaving out "
    "2026-11-05; the days left out could only raise the peak, so the true gain is "
    "nearer zero"
)


def test_with_a_held_day_unknown_the_known_days_give_the_peak_its_share_and_the_gain():
    items = computed([FIRST, UNREAD]).items
    assert set(KNOWN) <= set(items)
    assert items[KNOWN_PEAK]["value"] == 152_425.0
    assert items[KNOWN_SHARE]["value"] == pytest.approx(15_242_500 / 16_000_000)
    assert items[KNOWN_RETURN]["value"] == pytest.approx(90_000 / 15_242_500)
    for name in KNOWN:
        assert items[name]["n"] == 1, name
        assert items[name]["params"]["held_days"] == 2, name
        assert items[name]["params"]["left_out"] == ["2026-11-05"], name
    assert [items[name]["unit"] for name in KNOWN] == ["₹", "ratio", "ratio"]


def test_the_figures_over_every_held_day_stay_unknown_beside_them():
    items = computed([FIRST, UNREAD]).items
    for name in FIGURES:
        assert items[name]["value"] is None, name
        assert items[name]["needs"] == "every held day's margin", name


def test_a_view_with_every_held_day_known_gives_only_the_figures_over_every_day():
    items = computed([FIRST, SECOND]).items
    assert not set(KNOWN) & set(items)


def test_with_no_held_day_known_the_known_figures_say_there_is_none():
    unread_too = UNREAD | {"date": FIRST_DAY}
    items = computed([unread_too, UNREAD]).items
    assert set(KNOWN) <= set(items)
    for name in KNOWN:
        assert items[name]["value"] is None, name
        assert items[name]["n"] == 0, name
        assert items[name]["params"]["reason"] == NO_KNOWN_DAY, name


def test_without_capital_the_known_share_needs_it_and_the_rest_stand():
    items = computed([FIRST, UNREAD], capital=None).items
    assert set(KNOWN) <= set(items)
    assert items[KNOWN_SHARE]["value"] is None
    assert items[KNOWN_SHARE]["needs"] == "capital"
    assert items[KNOWN_PEAK]["value"] == 152_425.0
    assert items[KNOWN_RETURN]["value"] is not None


def test_an_unknown_net_day_leaves_the_known_gain_unknown_and_the_known_peak():
    dates = [FIRST_DAY, SECOND_DAY]
    days = [day_row(dates[0], 150_000), day_row(dates[1], -60_000, net_pnl=None)]
    view = of(view_of(days, capital=16_000_000), [FIRST, UNREAD])
    items = compute(view, NONE, {}).items
    assert set(KNOWN) <= set(items)
    assert items[KNOWN_RETURN]["value"] is None
    assert items[KNOWN_RETURN]["needs"] == NEEDS_NET
    assert items[KNOWN_PEAK]["value"] == 152_425.0


def test_many_days_left_out_are_named_up_to_ten_then_counted():
    unread = [UNREAD | {"date": FIRST_DAY.replace(day=day)} for day in range(10, 22)]
    items = computed([FIRST, *unread]).items
    assert set(KNOWN) <= set(items)
    said = items[KNOWN_PEAK]["params"]["reading"]
    named = ", ".join(f"2026-11-{day}" for day in range(10, 20))
    assert said == f"over 1 of 13 held days, leaving out {named} and 2 more"
    assert len(items[KNOWN_PEAK]["params"]["left_out"]) == 12


def test_the_known_peak_and_its_share_read_over_the_known_days():
    items = computed([FIRST, UNREAD]).items
    for name in (KNOWN_PEAK, KNOWN_SHARE):
        assert items[name]["params"]["reading"] == LEFT_OUT, name


def test_the_known_gain_is_the_whole_net_over_the_known_peak_and_says_so():
    items = computed([FIRST, UNREAD], nets=(150_000, -60_000, 0)).items
    gain = items[KNOWN_RETURN]
    whole, known_days_only = 90_000 / 15_242_500, 150_000 / 15_242_500
    assert gain["value"] == pytest.approx(whole)
    assert gain["value"] != pytest.approx(known_days_only)
    assert gain["params"]["reading"] == WHOLE_NET


def test_a_capital_of_nothing_leaves_the_known_share_unknown():
    items = computed([FIRST, UNREAD], capital=0).items
    assert items[KNOWN_SHARE]["value"] is None
    assert items[KNOWN_SHARE]["needs"] == "capital"
    assert items[KNOWN_PEAK]["value"] == 152_425.0
