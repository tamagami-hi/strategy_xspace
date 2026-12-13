import json

from fyers_wide import world
from test_fyers_cli import Run

CHANGED = "candles.changed.json"


def test_frames_that_write_day_files_mark_the_candle_root_changed(tmp_path):
    run = Run(tmp_path, send=world().send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 0
    stamp = run.out / CHANGED
    assert not stamp.exists()
    assert (
        run("frames", "--stage", "1", "--from", "2026-11-26", "--to", "2026-11-26") == 0
    )
    marked = json.loads(stamp.read_text())
    assert marked == {
        "by": "frames",
        "written_at": "2026-12-03T03:35:00+00:00",
        "step": "1MIN",
        "stages": [1],
        "from": "2026-11-26",
        "to": "2026-11-26",
        "files": marked["files"],
    }
    assert marked["files"] > 0
    assert not list(run.out.glob("*.partial"))


def test_frames_that_write_no_day_file_leave_the_mark_alone(tmp_path):
    run = Run(tmp_path, send=world().send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 0
    assert (
        run("frames", "--stage", "1", "--from", "2018-01-01", "--to", "2018-01-02") == 0
    )
    assert not (run.out / CHANGED).exists()
