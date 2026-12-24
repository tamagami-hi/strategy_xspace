from datetime import date

import pytest
from fyers_world import at
from tools.fyers.columns import columns_of
from tools.fyers.daycells import DayCells

MONDAY, TUESDAY, WEDNESDAY = (date(2026, 11, n) for n in (23, 24, 25))


def answer(*stamps, close=10.0):
    return columns_of(
        {"s": "ok", "candles": [[t, 9.0, 11.0, 8.0, close, 75, 900] for t in stamps]}
    )


def seen(cells, day):
    return [
        (p.symbol, p.order, p.stamps.tolist(), p.cells[4].tolist())
        for p in cells.take(day)
    ]


@pytest.fixture(params=[1 << 30, 1])
def cells(tmp_path, request):
    return DayCells(tmp_path / "spill", request.param)


def test_an_answer_is_split_at_midnight_in_india_and_each_day_taken_once(cells):
    late, early = at(MONDAY, 23, 54), at(TUESDAY, 0, 0)
    assert cells.add(3, 7, answer(late, early, early + 60), MONDAY, WEDNESDAY) == 3
    assert cells.days() == [MONDAY, TUESDAY]
    assert seen(cells, TUESDAY) == [(3, 7, [early, early + 60], [1000, 1000])]
    assert cells.days() == [MONDAY]
    assert seen(cells, MONDAY) == [(3, 7, [late], [1000])]
    assert cells.days() == [] and seen(cells, MONDAY) == []


def test_a_candle_outside_the_asked_days_is_not_held(cells):
    stamps = [at(day, 9, 15) for day in (MONDAY, TUESDAY, WEDNESDAY)]
    assert cells.add(0, 0, answer(*stamps), TUESDAY, TUESDAY) == 1
    assert cells.days() == [TUESDAY]


def test_every_field_and_every_answer_of_a_day_comes_back_as_it_went_in(cells):
    first = answer(at(MONDAY, 9, 15), at(MONDAY, 9, 16), close=8.5)
    second = answer(at(MONDAY, 9, 16), at(TUESDAY, 9, 15), close=10.5)
    cells.add(0, 0, first, MONDAY, TUESDAY)
    cells.add(1, 1, second, MONDAY, TUESDAY)
    one, two = cells.take(MONDAY)
    assert [cell.tolist() for cell in one.cells] == [c.tolist() for c in first.cells]
    assert [cell.typecode for cell in one.cells] == list("BqqqqQQddddd")
    assert (two.symbol, two.order, two.cells[4].tolist()) == (1, 1, [1050])


def test_a_day_partly_on_the_disk_and_partly_in_memory_comes_back_whole(tmp_path):
    cells = DayCells(tmp_path / "spill", 1)
    cells.add(0, 0, answer(at(MONDAY, 9, 15)), MONDAY, MONDAY)
    cells.hold_bytes = 1 << 30
    cells.add(1, 1, answer(at(MONDAY, 9, 16)), MONDAY, MONDAY)
    assert [piece.symbol for piece in cells.take(MONDAY)] == [0, 1]


def test_the_days_written_last_go_to_the_disk_first_and_leave_nothing_there(tmp_path):
    folder = tmp_path / "spill"
    days = [date(2026, 11, n) for n in (2, 3, 4, 5)]
    held = answer(*(at(day, 9, 15) for day in days))
    size = DayCells(folder, 1 << 30)
    size.add(0, 0, held, days[0], days[-1])
    cells = DayCells(folder, size.size - 1)
    cells.add(0, 0, held, days[0], days[-1])
    assert sorted(path.name for path in folder.iterdir()) == [
        "2026-11-02.cells",
        "2026-11-03.cells",
        "2026-11-04.cells",
    ]
    assert cells.days() == days
    assert [len(cells.take(day)) for day in days] == [1, 1, 1, 1]
    assert list(folder.iterdir()) == []
    cells.close()
    assert not folder.exists()
