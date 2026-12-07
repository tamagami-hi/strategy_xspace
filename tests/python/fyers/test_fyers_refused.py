from datetime import date

from fyers_walls import (
    SERVER_ERROR,
    VIX,
    VIX_COVER,
    Walled,
    answers,
    asked,
    blocks,
    cover_file,
    run,
    spot_windows,
    vix_world,
)
from fyers_wide import world
from tools.fyers.ladder import STEPS

SINCE = date(2026, 3, 2)
WINDOWS = spot_windows(4)


def refusing_the_second_window() -> Walled:
    return Walled(vix_world(SINCE), blocks(VIX, WINDOWS[1], SERVER_ERROR))


def test_a_restart_over_a_walk_refused_part_way_asks_only_its_refused_window(
    tmp_path,
):
    run(refusing_the_second_window().send, tmp_path)
    before = (tmp_path / VIX_COVER).read_text()
    assert cover_file(tmp_path)["steps"][0]["stopped"] == "refused"
    again = refusing_the_second_window()
    summary, raw = run(again.send, tmp_path)
    assert [q["symbol"] for _, q in again.calls] == [VIX]
    assert asked(again.calls, VIX) == [WINDOWS[1]]
    assert answers(raw) == []
    assert (tmp_path / VIX_COVER).read_text() == before
    assert summary.fetched == 0 and summary.failed == 1


def test_a_refused_window_that_now_answers_is_kept_and_the_walk_goes_on(tmp_path):
    run(refusing_the_second_window().send, tmp_path)
    healed = vix_world(SINCE)
    run(healed.send, tmp_path)
    assert asked(healed.calls, VIX) == WINDOWS[1:]
    record = cover_file(tmp_path)
    cover = record["steps"][0]
    assert cover["stopped"] == "empty"
    assert [tuple(w[:2]) for w in cover["windows"]] == WINDOWS
    assert cover["first"] == healed.history[(VIX, "1")][0]
    gaps = record["gaps"]["1MIN"]
    assert (gaps["from"], gaps["to"]) == ("2026-03-02", "2026-12-02")
    again = vix_world(SINCE)
    run(again.send, tmp_path)
    assert asked(again.calls, VIX) == []


def test_adding_the_coarser_steps_reads_none_of_the_finest_steps_answers(tmp_path):
    run(world().send, tmp_path)
    coarser = world()
    _, raw = run(coarser.send, tmp_path, steps=STEPS)
    assert {q["resolution"] for _, q in coarser.calls if "resolution" in q} - {"1"}
    assert not [key for key in answers(raw) if key.startswith("1MIN/")]
