import json
from datetime import date, datetime, timedelta

from test_fyers_progress import NOW, Plain, on, small_store
from tools.fyers.ist import IST
from tools.fyers.progress_days import Progress
from tools.fyers.progress_storage import measure

YEARS_BEFORE = "1DAY/history/NSE:NIFTY50-INDEX/1262284200-1293819999"


def counted(out, count):
    (out / "_state" / "requests.json").write_text(
        json.dumps({"date": "2026-12-03", "count": count})
    )


def test_requests_a_minute_come_from_the_daily_counter_between_readings(tmp_path):
    out = small_store(tmp_path / "out")
    progress = Progress(out, Plain)
    counted(out, 1000)
    first = progress.snapshot(NOW)["requests"]
    assert first == {
        "date": "2026-12-03",
        "today": 1000,
        "per_minute": None,
        "over_minutes": 0.0,
    }
    counted(out, 1600)
    later = progress.snapshot(NOW + timedelta(minutes=2))["requests"]
    assert later["today"] == 1600
    assert later["per_minute"] == 300
    assert later["over_minutes"] == 2.0


def test_stage_5_has_a_calendar_reaching_back_to_its_oldest_window(tmp_path):
    out = small_store(tmp_path / "out")
    entry = {"key": YEARS_BEFORE, "file": "x.json", "s": "ok", "candles": 2400}
    with (out / "_state" / "checkpoints.jsonl").open("a") as log:
        log.write(json.dumps(entry) + "\n")
    snap = Progress(out, Plain).snapshot(NOW)
    assert date.fromisoformat(snap["first_day"]) <= date(2010, 1, 1)
    assert on(snap, "5", date(2010, 6, 4)) == "c"
    assert on(snap, "5", date(2026, 11, 27)) == "."
    assert on(snap, "1", date(2010, 6, 4)) == "."


def test_storage_sums_raw_answers_and_day_files_and_scales_the_sample(tmp_path):
    out = tmp_path / "out"
    for name, size in (("a.json.zst", 100), ("b.json.zst", 300)):
        path = out / "_raw" / "1MIN" / "history" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"z" * size)
    (out / "_raw" / "1MIN" / "history" / "c.json.zst.partial").write_bytes(b"z" * 50)
    for segment, size in (("INDEX", 70), ("CHAIN", 20), ("FUTURES", 6), ("FNO", 4)):
        day = (
            out / "1MIN" / segment / "NSE" / "BANKNIFTY" / "2026" / "2026-12-02.bin.zst"
        )
        day.parent.mkdir(parents=True)
        day.write_bytes(b"d" * size)
    at = datetime(2026, 12, 6, 8, 0, tzinfo=IST)
    found = measure(
        out,
        lambda: at,
        plain_size=lambda path: 6 * path.stat().st_size,
        sample_every=1,
    )
    assert found == {
        "started": "2026-12-06T08:00:00+05:30",
        "at": "2026-12-06T08:00:00+05:30",
        "raw_bytes": 400,
        "raw_files": 2,
        "raw_plain_bytes": 2400,
        "day_bytes": 100,
        "day_files": 4,
    }
    unknown = measure(out, lambda: at, plain_size=lambda path: None, sample_every=1)
    assert unknown["raw_plain_bytes"] is None
