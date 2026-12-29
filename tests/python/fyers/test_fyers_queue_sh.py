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
A_DAY, LAST_DAY, DAY_AFTER = "2026-12-29", "2026-12-31", "2027-01-01"
IS_DONE = "is done; the next begins"
CLOCK = """#!/bin/bash
if [[ $1 != -d ]]; then exec {date} -d "{day} {hour}:00" "$@"; fi
text=${{2/yesterday/{before}}}
text=${{text/today/{day}}}
exec {date} -d "${{text/tomorrow/{after}}}" "${{@:3}}"
"""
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
        (self.state / "limits.json").write_text(f'{{"date": "{today}", "count": 0}}')
        (self.state / "left-fno.txt").write_text(
            "NSE:ACC-EQ 2018-10-25 2025-07-31\\nNSE:M&MFIN-EQ 2018-10-25 2025-07-31\\n"
            "NSE:RAYMOND-BE 2018-10-25 2019-09-26\\n".replace("\\n", "\n")
        )
        self.rounded(A_DAY)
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
        self.clock(A_DAY)

    def clock(self, day, hour=17):
        at = datetime.fromisoformat(f"{day} {hour:02}:00")
        self.now = at.timestamp()
        os.utime(self.token, (self.now, self.now))
        held = self.out / "_raw" / "masters" / day
        held.mkdir(parents=True, exist_ok=True)
        (held / "MCX_COM.csv.zst").write_text("")
        before, after = (at.date() + timedelta(days=n) for n in (-1, 1))
        real = shutil.which("date")
        text = CLOCK.format(date=real, day=day, hour=hour, before=before, after=after)
        self.stub("date", text)

    def rounded(self, day):
        (self.state / "topup.round").write_text(f"{day}\n")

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
    def slept(self):
        path = self.home / "sleeps"
        return path.read_text().split() if path.exists() else []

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


def day_files(stage, to=A_DAY):
    since, whole = f"--from {SINCE} --to {to}", f"--from {NSE} --to {to}"
    frames, fno = f"frames --stage {stage} {since}", f"fno {since}"
    left = " ".join(f"--underlying {name}" for name in ("ACC", "M&MFIN", "RAYMOND"))
    return {
        "1": [frames, f"expiries {since}", fno],
        "2": [frames, fno],
        "3": [frames],
        "4": [frames, fno],
        "6": [f"fno --exchange MCX --from {MCX} --to {to}"],
        "7": [f"fno --exchange MCX --from {MCX} --to {to}"],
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
    queue.until(lambda: IS_DONE in queue.log)
    assert queue.downloads() == [*ROUND, "8"]
    expected = [line for stage in [*ROUND, "8"] for line in day_files(stage)]
    *files, days = queue.converted()
    assert files == expected
    assert days == "days --year 2026"
    assert not (queue.state / "topup.queue").read_text()
    assert not (queue.state / "topup.convert").read_text()


def test_with_no_left_stock_found_the_wide_files_of_every_stock_are_not_asked(queue):
    (queue.state / "left-fno.txt").write_text("")
    queue.lines("8")
    queue.start()
    queue.until(lambda: IS_DONE in queue.log)
    assert queue.converted()[:-1] == day_files("8")[:1]


def test_each_left_stock_is_one_whole_argument_of_the_one_call(queue):
    queue.lines("8")
    queue.start()
    queue.until(lambda: IS_DONE in queue.log)
    (argv,) = [entry[1] for entry in queue.calls() if entry[1][0] == "fno"]
    names = [argv[n + 1] for n, word in enumerate(argv) if word == "--underlying"]
    assert names == ["ACC", "M&MFIN", "RAYMOND"]


def test_one_conversion_at_a_time_under_nice_and_a_memory_limit(queue):
    queue.lines("1", "2", "4")
    queue.start()
    queue.until(lambda: IS_DONE in queue.log)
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
    queue.until(lambda: IS_DONE in queue.log)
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
    queue.until(lambda: IS_DONE in queue.log)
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
    queue.until(lambda: IS_DONE in queue.log)
    assert queue.converted()[:-1] == day_files("1")


def test_a_rejected_token_waits_for_the_next_login_and_asks_the_stage_again(queue):
    queue.lines("3")
    (queue.home / "codes-topup---stage-3").write_text("3 0")
    queue.start()
    queue.until(lambda: "waiting for the day's FYERS login" in queue.log)
    assert queue.downloads() == ["3"] and not queue.converted()
    later = queue.now + 5
    os.utime(queue.token, (later, later))
    queue.until(lambda: IS_DONE in queue.log)
    assert queue.downloads() == ["3", "3"]
    assert queue.converted()[0] == day_files("3")[0]


def test_a_network_error_is_asked_again_and_another_failure_stops_the_queue(queue):
    queue.lines("3")
    (queue.home / "codes-topup---stage-3").write_text("5 1")
    script = queue.start()
    assert script.wait(timeout=30) == 1
    assert queue.downloads() == ["3", "3"]
    assert "60" in queue.slept
    assert "stopped: exit 1" in queue.log
    assert (queue.state / "topup.queue").read_text() == "3\n"
    assert not queue.converted()


def test_a_conversion_that_fails_is_named_and_the_queue_goes_on(queue):
    queue.lines("2", "3")
    (queue.home / "codes-frames---stage-2").write_text("1")
    queue.start()
    queue.until(lambda: IS_DONE in queue.log)
    assert "stage 2: frames exit 1: did frames --stage 2" in queue.log
    assert queue.converted()[:-1] == [*day_files("2"), *day_files("3")]


def test_a_new_round_begins_when_a_newer_weekday_is_over(queue):
    queue.rounded("2026-12-28")
    queue.start()
    queue.until(lambda: queue.downloads() == ROUND)
    assert f"a new round, to {A_DAY}" in queue.log


@pytest.mark.parametrize(("day", "hour"), [(LAST_DAY, 17), (DAY_AFTER, 9)])
def test_the_round_to_the_last_day_begins_as_any_other(queue, day, hour):
    queue.clock(day, hour)
    queue.rounded("2026-12-30")
    queue.start()
    queue.until(lambda: "the last one goes there once more" in queue.log)
    queue.until(lambda: queue.slept.count("60") > 3)
    assert f"a new round, to {LAST_DAY}" in queue.log
    assert queue.downloads() == ROUND
    assert not (queue.state / "topup.last-round").exists()


@pytest.mark.parametrize("day", [DAY_AFTER, "2027-01-04", "2029-06-12"])
def test_once_the_day_after_is_over_the_last_round_goes_there_again_and_the_queue_ends(
    queue, day
):
    queue.clock(day)
    queue.rounded(LAST_DAY)
    assert queue.start().wait(timeout=30) == 0
    assert f"the last round, to {LAST_DAY}, for what expired that day" in queue.log
    assert "the last round is done, and with it FYERS' work" in queue.log
    assert queue.downloads() == ROUND
    assert (queue.state / "topup.round").read_text() == f"{LAST_DAY}\n"
    assert queue.start().wait(timeout=30) == 0
    assert queue.downloads() == ROUND


def test_nothing_goes_over_the_last_day_whatever_the_clock_and_the_files_say(queue):
    queue.clock("2027-01-05")
    queue.rounded("2026-12-30")
    queue.lines("8", "3 --to 2027-01-04")
    (queue.state / "topup.convert").write_text("2 2027-01-04\n")
    assert queue.start().wait(timeout=30) == 0
    assert queue.downloads() == ["8", "3", *ROUND]
    ends = [line.rpartition("--to ")[2] for line in queue.asked() if "--to" in line]
    assert {end.split()[0] for end in ends} == {LAST_DAY}
    assert queue.converted()[:2] == day_files("2", LAST_DAY)
    years = [line for line in queue.asked() if line.startswith("days ")]
    assert set(years) == {"days --year 2026"}


def test_the_last_round_cut_short_is_gone_on_with_and_not_begun_again(queue):
    queue.clock(DAY_AFTER)
    queue.rounded(LAST_DAY)
    (queue.home / "codes-topup---stage-6").write_text("1")
    assert queue.start().wait(timeout=30) == 1
    assert queue.downloads() == ROUND[:4]
    assert queue.start().wait(timeout=30) == 0
    assert queue.downloads() == [*ROUND[:4], *ROUND[3:]]


def test_lines_added_while_it_waits_are_asked_so_the_last_round_can_begin_earlier(
    queue,
):
    queue.clock(DAY_AFTER, 9)
    queue.rounded(LAST_DAY)
    script = queue.start()
    queue.until(lambda: queue.slept.count("60") > 3)
    assert queue.downloads() == []
    queue.lines("8")
    queue.until(lambda: queue.log.count("the last one goes there once more") == 2)
    assert queue.downloads() == ["8"]
    (queue.state / "topup.last-round").write_text(DAY_AFTER)
    queue.lines(*ROUND)
    assert script.wait(timeout=30) == 0
    assert queue.downloads() == ["8", *ROUND]


def test_a_line_s_own_earlier_last_day_is_kept(queue):
    queue.lines("3 --to 2026-12-10", "3 --to=2026-12-11")
    queue.start()
    queue.until(lambda: IS_DONE in queue.log)
    asked = [line.split() for line in queue.asked() if line.startswith("topup ")]
    assert [words[words.index("--workers") - 1] for words in asked] == [
        "2026-12-10",
        "2026-12-11",
    ]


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
