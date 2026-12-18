import fcntl
import shutil
import subprocess
import time
from datetime import datetime

import pytest
from after_login_stubs import LISTS, LOGIN, SCRIPT, Loop

from tools.fyers.ist import IST


def epoch(day: int, hour: int, minute: int) -> int:
    return int(datetime(2026, 12, day, hour, minute, tzinfo=IST).timestamp())


def test_a_new_login_runs_masters_seconds_then_each_greeks_list_and_marks_them(
    tmp_path,
):
    loop = Loop(tmp_path)

    done = loop.once()

    assert done.returncode == 0, done.stdout + done.stderr
    assert loop.asked() == loop.round()
    assert all(loop.marker(name).is_file() for name in LISTS)
    assert loop.last == str(LOGIN)
    assert "stub seconds exit 0" in loop.log


def test_a_finished_list_is_skipped_and_a_failed_one_keeps_no_marker(tmp_path):
    loop = Loop(tmp_path)
    loop.marker("2026-11").parent.mkdir(parents=True)
    loop.marker("2026-11").write_text("exit 0\n")
    loop.codes_for("greeks-again", 1, 0)

    assert loop.once().returncode == 0

    whole = loop.round()
    assert loop.asked() == whole[:2] + whole[3:]
    assert not loop.marker("2023-05").exists()
    assert loop.marker("2020-03").is_file()
    assert "exit 1" in loop.log


def test_exit_three_waits_for_the_next_login(tmp_path):
    loop = Loop(tmp_path)
    loop.codes_for("seconds", 3)

    assert loop.once().returncode == 0

    assert loop.asked() == loop.round()[:2]
    assert loop.last == str(LOGIN)
    assert not any(loop.marker(name).exists() for name in LISTS)


def test_exit_five_asks_the_same_step_again_after_a_minute(tmp_path):
    loop = Loop(tmp_path)
    loop.codes_for("seconds", 5, 0)

    assert loop.once().returncode == 0

    whole = loop.round()
    assert loop.asked() == whole[:2] + ["sleep 60"] + whole[1:]


def test_exit_four_holds_the_downloads_until_the_next_ist_day(tmp_path):
    loop = Loop(tmp_path)
    loop.codes_for("seconds", 4, 0)

    assert loop.once().returncode == 0

    to_midnight = epoch(19, 0, 0) - loop.now
    whole = loop.round()
    assert loop.asked() == whole[:2] + [f"sleep {to_midnight}"] + whole


def test_the_six_oclock_stop_ends_the_round(tmp_path):
    loop = Loop(tmp_path)
    loop.codes_for("masters", 124)

    assert loop.once().returncode == 0

    assert loop.asked() == loop.round()[:1]
    assert loop.last == str(LOGIN)


def test_any_other_exit_is_logged_and_the_round_goes_on(tmp_path):
    loop = Loop(tmp_path)
    loop.codes_for("seconds", 1)

    assert loop.once().returncode == 0

    assert loop.asked() == loop.round()
    assert "exit 1" in loop.log


def test_a_login_already_handled_runs_nothing(tmp_path):
    loop = Loop(tmp_path)
    state = loop.out / "_state"
    state.mkdir(parents=True)
    (state / "after-login.last").write_text(f"{LOGIN}\n")

    assert loop.once().returncode == 0

    assert loop.asked() == []


def test_a_token_written_between_six_and_half_past_runs_nothing(tmp_path):
    loop = Loop(tmp_path)
    early = epoch(18, 6, 10)
    loop.login(early)
    loop.now = early + 60

    assert loop.once().returncode == 0

    assert loop.asked() == []
    assert "06:30" in loop.log
    assert loop.last == str(early)


def test_a_login_past_its_six_oclock_stop_runs_nothing(tmp_path):
    loop = Loop(tmp_path)
    loop.now = epoch(19, 6, 10)

    assert loop.once().returncode == 0

    assert loop.asked() == []
    assert loop.last == str(LOGIN)


def test_the_loop_waits_for_the_old_loops_lock(tmp_path):
    loop = Loop(tmp_path)
    lock = loop.out / "_state" / "loop.lock"
    lock.parent.mkdir(parents=True)
    with lock.open("w") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        running = loop.start()
        for _ in range(200):
            if "loop.lock" in loop.log:
                break
            time.sleep(0.05)
        assert "loop.lock" in loop.log
        assert loop.asked() == []
        fcntl.flock(held, fcntl.LOCK_UN)
    running.communicate(timeout=60)

    assert running.returncode == 0
    assert loop.asked() == loop.round()


def test_a_new_copy_written_over_the_running_script_does_not_change_it(tmp_path):
    copy = tmp_path / "vps" / "tools" / "fyers" / "after-login.sh"
    copy.parent.mkdir(parents=True)
    shutil.copy(SCRIPT, copy)
    loop = Loop(tmp_path, script=copy)

    done = loop.once(OVERWRITE=str(copy))

    assert done.returncode == 0, done.stdout
    assert copy.read_text() == "echo broken\nexit 9\n"
    assert loop.asked() == loop.round()
    assert "broken" not in done.stdout


@pytest.mark.skipif(
    shutil.which("shellcheck") is None, reason="shellcheck is not on PATH"
)
def test_the_script_passes_shellcheck_at_warning_severity():
    done = subprocess.run(
        ["shellcheck", "--severity=warning", str(SCRIPT)],
        check=False,
        capture_output=True,
        text=True,
    )
    assert done.returncode == 0, done.stdout
