from datetime import date, timedelta

from fyers_world import at, minutes, weekdays
from tools.fyers.ist import day_start, ist_day
from tools.fyers.ladder import STEPS, Cover, Refused, climb, cutoff, walk

END = date(2026, 12, 2)
BOUNDARY = day_start(END + timedelta(days=1))
ONE_MIN, THREE_MIN, ONE_DAY, ONE_MONTH = STEPS[0], STEPS[1], STEPS[9], STEPS[10]


class Fyers:
    def __init__(
        self, held: dict[str, list[int]], refuse: frozenset[str] = frozenset()
    ):
        self.held = held
        self.refuse = refuse
        self.asked: list[tuple[str, int, int]] = []

    def fetch(self, step, start, end):
        self.asked.append((step.name, start, end))
        if step.name in self.refuse:
            return Refused(None)
        return [t for t in self.held.get(step.name, []) if start <= t <= end]


def test_each_coarser_step_is_asked_only_before_the_finer_ones_first_candle():
    one = minutes(weekdays(date(2026, 1, 5), END))
    three = [t for t in minutes(weekdays(date(2025, 6, 2), END)) if t % 180 == 0]
    day = [day_start(d) for d in weekdays(date(2020, 1, 1), END)]
    fyers = Fyers({"1MIN": one, "3MIN": three, "1DAY": day})
    covers = climb(STEPS, BOUNDARY, fyers.fetch, contract=False)
    by_step = {cover.step: cover for cover in covers}
    assert by_step["1MIN"].first == one[0]
    asked_three = [(s, e) for name, s, e in fyers.asked if name == "3MIN"]
    assert asked_three and all(e < one[0] for _, e in asked_three)
    assert by_step["3MIN"].first == three[0]
    asked_day = [(s, e) for name, s, e in fyers.asked if name == "1DAY"]
    assert all(e < day_start(ist_day(three[0])) for _, e in asked_day)
    assert by_step["1DAY"].first == day[0]
    asked_month = [(s, e) for name, s, e in fyers.asked if name == "1MONTH"]
    assert all(e < day_start(date(2020, 1, 1)) for _, e in asked_month)


def test_no_step_is_ever_asked_for_time_a_finer_step_covers():
    one = minutes(weekdays(date(2026, 3, 2), END))
    held = {name: one for name in ("1MIN", "3MIN", "5MIN")}
    fyers = Fyers(held)
    climb(STEPS, BOUNDARY, fyers.fetch, contract=False)
    covered_from = one[0]
    assert all(e < covered_from for name, _, e in fyers.asked if name != "1MIN")


def test_the_cut_for_a_day_or_a_month_leaves_out_the_partly_covered_day_or_month():
    first = at(date(2026, 3, 18), 11, 0)
    assert cutoff(THREE_MIN, first) == first - 1
    assert cutoff(ONE_DAY, first) == day_start(date(2026, 3, 18)) - 1
    assert cutoff(ONE_MONTH, first) == day_start(date(2026, 3, 1)) - 1


def test_one_minute_is_walked_back_in_100_day_windows_until_an_empty_one():
    one = minutes(weekdays(date(2025, 1, 1), END))
    fyers = Fyers({"1MIN": one})
    cover = walk(ONE_MIN, BOUNDARY, fyers.fetch)
    spans = [(ist_day(s), ist_day(e)) for _, s, e in fyers.asked]
    assert spans[0] == (END - timedelta(days=99), END)
    assert all(
        b == a - timedelta(days=1)
        for (_, b), (a, _) in zip(spans[1:], spans[:-1], strict=True)
    )
    assert cover.stopped == "empty"
    assert cover.first == one[0] and cover.last == one[-1]
    assert sum(w.candles for w in cover.windows) == len(one)


def test_a_contract_that_starts_inside_a_window_stops_without_an_empty_probe():
    one = minutes(weekdays(date(2026, 10, 20), END))
    fyers = Fyers({"1MIN": one})
    cover = walk(ONE_MIN, BOUNDARY, fyers.fetch, shortcut=True)
    assert cover.stopped == "started"
    assert len(fyers.asked) == 1


def test_a_contract_listed_inside_a_window_asks_no_coarser_step():
    one = minutes(weekdays(date(2026, 10, 20), END))
    fyers = Fyers({"1MIN": one, "1DAY": [day_start(date(2026, 10, 1))]})
    covers = climb(STEPS, BOUNDARY, fyers.fetch, contract=True)
    assert [c.step for c in covers] == ["1MIN"]


def test_a_stock_listed_inside_a_window_is_still_walked_to_an_empty_window_and_probed():
    one = minutes(weekdays(date(2026, 10, 20), END))
    fyers = Fyers({"1MIN": one, "1DAY": [day_start(date(2026, 10, 1))]})
    covers = climb(STEPS, BOUNDARY, fyers.fetch, contract=False)
    assert covers[0].stopped == "empty"
    assert [c.step for c in covers] == [s.name for s in STEPS]
    assert {c.step: c.first for c in covers}["1DAY"] == day_start(date(2026, 10, 1))


def test_a_contract_without_any_one_minute_candle_asks_no_coarser_step():
    fyers = Fyers({})
    covers = climb(STEPS, BOUNDARY, fyers.fetch, contract=True)
    assert [c.step for c in covers] == ["1MIN"]
    assert covers[0].first is None and covers[0].stopped == "empty"


def test_an_index_without_any_one_minute_candle_still_probes_each_coarser_step_once():
    fyers = Fyers({})
    covers = climb(STEPS, BOUNDARY, fyers.fetch, contract=False)
    assert [c.step for c in covers] == [s.name for s in STEPS]
    assert len(fyers.asked) == len(STEPS)


def test_a_refused_window_stops_the_ladder_for_that_instrument():
    one = minutes(weekdays(date(2026, 1, 5), END))
    fyers = Fyers({"1MIN": one}, refuse=frozenset({"1MIN"}))
    covers = climb(STEPS, BOUNDARY, fyers.fetch, contract=False)
    assert [(c.step, c.stopped) for c in covers] == [("1MIN", "refused")]


def test_candles_outside_the_asked_span_do_not_count_as_covering():
    inside = minutes([date(2026, 11, 2)])

    def fetch(step, start, end):
        return inside + [end + 3600]

    cover = walk(ONE_MIN, BOUNDARY, fetch)
    assert cover.last == inside[-1]
    assert cover.windows[0].outside == 1


def test_steps_follow_the_operators_ladder():
    assert [s.name for s in STEPS] == [
        "1MIN",
        "3MIN",
        "5MIN",
        "10MIN",
        "15MIN",
        "30MIN",
        "60MIN",
        "120MIN",
        "240MIN",
        "1DAY",
        "1MONTH",
    ]
    assert [s.resolution for s in STEPS] == [
        "1",
        "3",
        "5",
        "10",
        "15",
        "30",
        "60",
        "120",
        "240",
        "1D",
        "1M",
    ]
    assert {s.span_days for s in STEPS[:9]} == {100} and {
        s.span_days for s in STEPS[9:]
    } == {366}
    assert isinstance(Cover, type)
