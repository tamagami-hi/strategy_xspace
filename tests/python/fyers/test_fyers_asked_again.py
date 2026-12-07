from datetime import date, timedelta

from fyers_walls import SERVER_ERROR, VIX, Walled, refusal, run, vix_world
from fyers_wide import MASTERS, TODAY, world
from test_fyers_expiry_day import OPTION, OPTION_COVER, PLACE, expiring_master_text
from test_fyers_oldest_edge import edged
from test_fyers_progress import NOW, Plain, on, snapshot, stage
from test_fyers_progress_expiry import (
    kept_expiring,
    masters_kept,
    refused_as_live,
    vix_served,
)
from test_fyers_refused import refusing_the_second_window
from tools.fyers.coverage import coverage_record
from tools.fyers.files import append_line, write_json
from tools.fyers.ist import day_start
from tools.fyers.ladder import STEPS, Cover
from tools.fyers.progress_page import PAGE
from tools.fyers.rawstore import ErrorLog, Raw
from tools.fyers.report import status

BEFORE_FYERS_FIRST_DAY = (date(2026, 1, 15), date(2026, 3, 17))
STILL_REFUSED_DAY = date(2026, 6, 15)
NOT_ASKED = (
    "(before a series' first day on FYERS, or on an endpoint the download "
    "no longer asks)"
)


def edge_run(out, steps=STEPS[:1]):
    masters_kept(out)
    run(edged().send, out, steps)
    return out


def refused_keys(out) -> set[str]:
    return {e["key"] for e in ErrorLog(out / "_state" / "errors.jsonl").entries()}


def status_of(out) -> str:
    return status(None, out, Raw(out, Plain()), NOW, out, None, TODAY)


def refusing_three_minutes(query: dict):
    if query.get("symbol") == VIX and query.get("resolution") == "3":
        return refusal(SERVER_ERROR)
    return None


def test_windows_before_fyers_first_day_are_neither_planned_nor_refused(tmp_path):
    snap = snapshot(edge_run(tmp_path))
    assert stage(snap, 1)["refused"] == 0
    for day in BEFORE_FYERS_FIRST_DAY:
        assert on(snap, "1", day, "pending") == 0
        assert on(snap, "1", day) == "."


def test_a_walk_still_refused_counts_and_marks_its_days_only_fyers_fails(tmp_path):
    masters_kept(tmp_path)
    run(refusing_the_second_window().send, tmp_path)
    snap = snapshot(tmp_path)
    assert stage(snap, 1)["refused"] == 1
    assert on(snap, "1", STILL_REFUSED_DAY) == "f"


def test_coarser_steps_before_fyers_first_day_are_not_counted_refused(tmp_path):
    snap = snapshot(edge_run(tmp_path, STEPS))
    assert stage(snap, 5)["refused"] == 0


def test_a_coarser_step_still_refused_counts(tmp_path):
    masters_kept(tmp_path)
    fyers = Walled(vix_world(date(2026, 3, 2)), refusing_three_minutes)
    run(fyers.send, tmp_path, STEPS)
    assert stage(snapshot(tmp_path), 5)["refused"] == 1


def test_status_fails_only_what_the_next_download_asks_again(tmp_path):
    out = edge_run(tmp_path)
    refused = len(refused_keys(out))
    assert refused > 2
    lines = status_of(out).splitlines()
    assert "Failing: 0 requests, asked again on the next download" in lines
    assert f"Not asked again: {refused} refused requests {NOT_ASKED}" in lines


def test_status_does_not_fail_a_refusal_on_an_endpoint_no_longer_asked(tmp_path):
    out = kept_expiring(tmp_path)
    refused_as_live(out)
    lines = status_of(out).splitlines()
    assert "Failing: 0 requests, asked again on the next download" in lines
    assert f"Not asked again: 2 refused requests {NOT_ASKED}" in lines


def test_status_still_fails_a_walk_refused_part_way(tmp_path):
    run(refusing_the_second_window().send, tmp_path)
    lines = status_of(tmp_path).splitlines()
    assert "Failing: 1 request, asked again on the next download" in lines
    assert f"Not asked again: 0 refused requests {NOT_ASKED}" in lines


def test_a_refusal_under_a_record_of_another_endpoint_is_asked_again(tmp_path):
    masters_kept(tmp_path, expiring_master_text())
    run(vix_served(world()).send, tmp_path, masters=MASTERS)
    started = Cover("1MIN", None, None, (), "start")
    record = coverage_record(OPTION, "option", "history-oi", [started], [])
    write_json(tmp_path / OPTION_COVER, record)
    end = day_start(TODAY + timedelta(days=1)) - 1
    start = day_start(TODAY - timedelta(days=99))
    key = f"1MIN/expired-greeks/{PLACE}/{OPTION}/{start}-{end}"
    line = {"key": key, "code": -99, "message": "Something went wrong"}
    append_line(tmp_path / "_state" / "errors.jsonl", line)
    lines = status_of(tmp_path).splitlines()
    assert "Failing: 1 request, asked again on the next download" in lines


def test_the_page_says_a_refusal_is_asked_on_the_next_download_and_what_is_not():
    assert "asked again each run" not in PAGE
    assert PAGE.count("asked again on the next download") == 2
    assert "before its first day on FYERS" in PAGE
