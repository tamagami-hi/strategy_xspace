import json
import os
import shutil
import signal
import subprocess
import sys
import time
from datetime import date, datetime, timedelta
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[3] / "tools" / "fyers" / "queue.sh"
SINCE, NSE, MCX = "2026-12-03", "2018-10-10", "2018-10-11"
ROUND = ["1", "2", "3", "6", "4", "7"]
FAKE = """#!{python}
import json, os, subprocess, sys, time
from pathlib import Path
if sys.argv[1:2] != ["-m"]:
    os.execv(sys.executable, [sys.executable, *sys.argv[1:]])
home, argv = Path({home!r}), sys.argv[3:]
def note(kind):
    limit = subprocess.run(["bash", "-c", "ulimit -v"], capture_output=True, text=True)
    entry = [kind, argv, time.monotonic(), limit.stdout.strip(), os.nice(0)]
    with (home / "calls.jsonl").open("a") as log:
        log.write(json.dumps(entry) + "\\n")
note("begins")
hold = home / ("hold-" + argv[0])
while hold.exists():
    time.sleep(0.02)
codes = home / ("codes-" + "-".join(argv[:3]))
left = codes.read_text().split() if codes.exists() else []
codes.write_text(" ".join(left[1:])) if left else None
print("did " + " ".join(argv))
note("ends")
sys.exit(int(left[0]) if left else 0)
"""


class Queue:
    def __init__(self, tmp_path):
        self.home, self.out = tmp_path, tmp_path / "ohlc"
        self.state = self.out / "_state"
        (self.state / "frames").mkdir(parents=True)
        today = date.today().isoformat()
        held = self.out / "_raw" / "masters" / today
        held.mkdir(parents=True)
        (held / "MCX_COM.csv.zst").write_text("")
        (self.state / "limits.json").write_text(f'{{"date": "{today}", "count": 0}}')
        (self.state / "left-fno.txt").write_text(
            "NSE:ACC-EQ 2018-10-25 2025-07-31\\nNSE:M&MFIN-EQ 2018-10-25 2025-07-31\\n"
            "NSE:RAYMOND-BE 2018-10-25 2019-09-26\\n".replace("\\n", "\n")
        )
        (self.state / "topup.round").write_text("2999-01-01\n")
        self.token = tmp_path / "token.json"
        self.token.write_text("{}")
        self.tools = tmp_path / "bin"
        self.tools.mkdir()
        self.stub("python3", FAKE.format(python=sys.executable, home=str(tmp_path)))
        self.stub(
            "sleep",
            f'#!/bin/sh\necho "$1" >> "{tmp_path}/sleeps"\nexec /bin/sleep 0.02\n',
        )
        self.running = []

    def stub(self, name, text):
        (self.tools / name).write_text(text)
        (self.tools / name).chmod(0o755)

    def lines(self, *lines):
        (self.state / "topup.queue").write_text("".join(f"{n}\n" for n in lines))

    def start(self):
        env = {
            **os.environ,
            "PATH": f"{self.tools}:{os.environ['PATH']}",
            "FYERS_OUT": str(self.out),
            "FYERS_TOKEN": str(self.token),
            "FYERS_VPS_FOLDER": str(self.home),
        }
        script = subprocess.Popen(
            ["bash", str(SCRIPT)],
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            start_new_session=True,
        )
        self.running.append(script)
        return script

    def stop(self, script):
        try:
            os.killpg(script.pid, signal.SIGKILL)
        except ProcessLookupError:
            return
        script.wait(timeout=10)

    def calls(self, kind="begins"):
        path = self.home / "calls.jsonl"
        found = (
            [json.loads(s) for s in path.read_text().splitlines()]
            if path.exists()
            else []
        )
        return [entry for entry in found if entry[0] == kind]

    def asked(self, kind="begins"):
        return [" ".join(entry[1]) for entry in self.calls(kind)]

    def converted(self):
        return [line for line in self.asked() if not line.startswith("topup ")]

    def downloads(self):
        found = [line.split() for line in self.asked()]
        return [words[2] for words in found if words[0] == "topup"]

    @property
    def log(self):
        path = self.state / "topup.log"
        return path.read_text() if path.exists() else ""

    def until(self, ready):
        for _ in range(1500):
            if ready():
                return
            time.sleep(0.02)
        raise AssertionError(f"not reached; the log:\n{self.log}\n{self.asked()}")


@pytest.fixture
def queue(tmp_path):
    queue = Queue(tmp_path)
    yield queue
    for script in queue.running:
        queue.stop(script)


def over():
    now = datetime.now()
    day = now.date() if now.hour >= 16 else now.date() - timedelta(days=1)
    return day.isoformat()


def day_files(stage):
    since, whole = f"--from {SINCE} --to {over()}", f"--from {NSE} --to {over()}"
    frames, fno = f"frames --stage {stage} {since}", f"fno {since}"
    left = " ".join(f"--underlying {name}" for name in ("ACC", "M&MFIN", "RAYMOND"))
    return {
        "1": [frames, f"expiries {since}", fno],
        "2": [frames, fno],
        "3": [frames],
        "4": [frames, fno],
        "6": [f"fno --exchange MCX --from {MCX} --to {over()}"],
        "7": [f"fno --exchange MCX --from {MCX} --to {over()}"],
        "8": [
            f"frames --stage 8 {whole}",
            f"fno --exchange NSE {left} {whole}",
        ],
    }[stage]


def test_every_stage_is_followed_by_all_its_day_files_and_the_round_by_the_year_files(
    queue,
):
    queue.lines(*ROUND, "8")
    queue.start()
    queue.until(lambda: "is done; the next begins" in queue.log)
    assert queue.downloads() == [*ROUND, "8"]
    expected = [line for stage in [*ROUND, "8"] for line in day_files(stage)]
    *files, days = queue.converted()
    assert files == expected
    assert days.startswith("days --year 2026")
    assert not (queue.state / "topup.queue").read_text()
    assert not (queue.state / "topup.convert").read_text()


def test_with_no_left_stock_found_the_wide_files_of_every_stock_are_not_asked(queue):
    (queue.state / "left-fno.txt").write_text("")
    queue.lines("8")
    queue.start()
    queue.until(lambda: "is done; the next begins" in queue.log)
    assert queue.converted()[:-1] == day_files("8")[:1]


def test_each_left_stock_is_one_whole_argument_of_the_one_call(queue):
    queue.lines("8")
    queue.start()
    queue.until(lambda: "is done; the next begins" in queue.log)
    (argv,) = [entry[1] for entry in queue.calls() if entry[1][0] == "fno"]
    names = [argv[n + 1] for n, word in enumerate(argv) if word == "--underlying"]
    assert names == ["ACC", "M&MFIN", "RAYMOND"]


def test_one_conversion_at_a_time_under_nice_and_a_memory_limit(queue):
    queue.lines("1", "2", "4")
    queue.start()
    queue.until(lambda: "is done; the next begins" in queue.log)
    begins = [e for e in queue.calls("begins") if e[1][0] != "topup"]
    ends = [e for e in queue.calls("ends") if e[1][0] != "topup"]
    assert [e[1] for e in begins] == [e[1] for e in ends]
    assert all(b[2] >= e[2] for b, e in zip(begins[1:], ends))
    assert {(e[3], e[4] >= 15) for e in begins} == {("3000000", True)}
    downloads = [e for e in queue.calls("begins") if e[1][0] == "topup"]
    assert {e[3] for e in downloads} == {"unlimited"}


def test_the_next_download_does_not_wait_for_a_conversion(queue):
    queue.lines("1", "2")
    (queue.home / "hold-frames").write_text("")
    queue.start()
    queue.until(lambda: "topup --stage 2" in " ".join(queue.asked("ends")))
    queue.until(lambda: queue.converted() == day_files("1")[:1])
    (queue.home / "hold-frames").unlink()
    queue.until(lambda: "is done; the next begins" in queue.log)
    assert queue.converted()[:-1] == [*day_files("1"), *day_files("2")]


def test_a_conversion_cut_short_is_done_again_by_the_next_start(queue):
    queue.lines("1", "4")
    hold = queue.home / "hold-expiries"
    hold.write_text("")
    script = queue.start()
    queue.until(lambda: queue.downloads() == ["1", "4"] and len(queue.converted()) == 2)
    queue.until(lambda: "stage 4: download exit 0" in queue.log)
    queue.until(lambda: not (queue.state / "topup.queue").read_text())
    assert len((queue.state / "topup.convert").read_text().splitlines()) == 2
    queue.stop(script)
    hold.unlink()
    (queue.home / "calls.jsonl").unlink()
    (queue.state / "topup.log").unlink()
    queue.start()
    queue.until(lambda: "is done; the next begins" in queue.log)
    assert queue.downloads() == []
    assert queue.converted()[:-1] == [*day_files("1"), *day_files("4")]


def test_a_conversion_left_running_neither_blocks_the_next_start_nor_is_done_twice(
    queue,
):
    queue.lines("1")
    hold = queue.home / "hold-expiries"
    hold.write_text("")
    script = queue.start()
    queue.until(lambda: len(queue.converted()) == 2)
    queue.until(lambda: not (queue.state / "topup.queue").read_text())
    os.kill(script.pid, signal.SIGKILL)
    script.wait(timeout=10)
    again = queue.start()
    time.sleep(0.5)
    assert again.poll() is None
    hold.unlink()
    queue.until(lambda: "is done; the next begins" in queue.log)
    assert queue.converted()[:-1] == day_files("1")


def test_a_rejected_token_waits_for_the_next_login_and_asks_the_stage_again(queue):
    queue.lines("3")
    (queue.home / "codes-topup---stage-3").write_text("3 0")
    queue.start()
    queue.until(lambda: "waiting for the day's FYERS login" in queue.log)
    assert queue.downloads() == ["3"] and not queue.converted()
    later = time.time() + 5
    os.utime(queue.token, (later, later))
    queue.until(lambda: "is done; the next begins" in queue.log)
    assert queue.downloads() == ["3", "3"]
    assert queue.converted()[0] == day_files("3")[0]


def test_a_network_error_is_asked_again_and_another_failure_stops_the_queue(queue):
    queue.lines("3")
    (queue.home / "codes-topup---stage-3").write_text("5 1")
    script = queue.start()
    assert script.wait(timeout=30) == 1
    assert queue.downloads() == ["3", "3"]
    assert "60" in (queue.home / "sleeps").read_text().split()
    assert "stopped: exit 1" in queue.log
    assert (queue.state / "topup.queue").read_text() == "3\n"
    assert not queue.converted()


def test_a_conversion_that_fails_is_named_and_the_queue_goes_on(queue):
    queue.lines("2", "3")
    (queue.home / "codes-frames---stage-2").write_text("1")
    queue.start()
    queue.until(lambda: "is done; the next begins" in queue.log)
    assert "stage 2: frames exit 1: did frames --stage 2" in queue.log
    assert queue.converted()[:-1] == [*day_files("2"), *day_files("3")]


def test_a_new_round_begins_when_a_newer_weekday_is_over(queue):
    (queue.state / "topup.round").write_text("2020-01-01\n")
    queue.lines()
    queue.start()
    queue.until(lambda: queue.downloads() == ROUND)
    assert "a new round, to " in queue.log


def test_a_second_copy_does_not_start(queue):
    queue.lines("3")
    (queue.home / "hold-topup").write_text("")
    queue.start()
    queue.until(lambda: queue.downloads() == ["3"])
    assert queue.start().wait(timeout=10) == 1
    assert queue.downloads() == ["3"]


@pytest.mark.skipif(
    shutil.which("shellcheck") is None, reason="shellcheck is not on PATH"
)
def test_the_script_passes_shellcheck():
    done = subprocess.run(
        ["shellcheck", str(SCRIPT)], check=False, capture_output=True, text=True
    )
    assert done.returncode == 0, done.stdout
