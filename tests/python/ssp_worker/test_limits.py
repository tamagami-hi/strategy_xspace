import json
import os
import re
import signal
import subprocess
import sys
import time

import pytest
from builders import daily_view, fixed_market, fixed_series, write_market, write_view
from conftest import (
    LIMITS,
    job_row,
    queue_analysis,
    run_child,
    set_limit,
    write_job,
)
from test_supervisor import children_of, drive, ended, supervisor

from ssp_worker.analyses import FULL
from ssp_worker.inputs import MEMORY_EXCEEDED
from ssp_worker.supervisor import Limits, environment

GIB = 2**30


def blocked(queued):
    daily = queued.folder / "view" / "daily.parquet"
    daily.unlink()
    os.mkfifo(daily)


def proc_limits(pid):
    found = {}
    with open(f"/proc/{pid}/limits") as file:
        for line in file.readlines()[1:]:
            name = line[:26].strip()
            found[name] = line[26:].split()[:2]
    return found


def wait_for(condition, seconds=30):
    deadline = time.monotonic() + seconds
    while not condition():
        assert time.monotonic() < deadline, "it did not happen in time"
        time.sleep(0.05)


def test_the_child_sets_the_limits_job_json_names_once_its_libraries_are_in(folder):
    limits = {"cpu_seconds": 7, "memory_mib": 3000, "open_files": 256}
    limits["file_size_bytes"] = 2 * GIB
    write_job(folder, limits=limits)
    daily = folder / "view" / "daily.parquet"
    daily.unlink()
    os.mkfifo(daily)
    child = subprocess.Popen(
        [sys.executable, "-I", "-m", "ssp_worker.child", str(folder)],
        cwd=folder,
        env=environment(folder),
        stderr=subprocess.DEVNULL,
    )
    try:
        wait_for(lambda: proc_limits(child.pid)["Max open files"] == ["256", "256"])
        found = proc_limits(child.pid)
        assert found["Max address space"] == [str(3000 * 2**20)] * 2
        assert found["Max cpu time"] == ["7", "12"]
        assert found["Max file size"] == [str(2 * GIB)] * 2
        assert found["Max core file size"] == ["0", "0"]
    finally:
        child.kill()
        child.wait()


PEAK = """
import sys
from ssp_worker import child
code = child.main(sys.argv[1:])
status = dict(line.split(":", 1) for line in open("/proc/self/status"))
print(code, status["VmPeak"].split()[0])
"""


def test_a_full_analysis_reserves_under_half_its_address_space(folder):
    write_job(folder, analyses=FULL, limits=LIMITS | {"memory_mib": 2048})
    ran = subprocess.run(
        [sys.executable, "-I", "-c", PEAK, str(folder)],
        cwd=folder,
        env=environment(folder),
        capture_output=True,
        text=True,
        timeout=120,
    )
    assert ran.returncode == 0, ran.stderr[-2000:]
    code, peak_kib = ran.stdout.split()
    assert code == "0", ran.stderr[-2000:]
    assert int(peak_kib) < 1024 * 1024, f"VmPeak {int(peak_kib) // 1024} MiB"


def test_a_job_json_without_limits_is_refused(folder):
    write_job(folder, limits=None)
    ran = subprocess.run(
        [sys.executable, "-I", "-m", "ssp_worker.child", str(folder)],
        cwd=folder,
        env={"PATH": os.environ.get("PATH", "")},
        capture_output=True,
        text=True,
        timeout=120,
    )
    assert ran.returncode == 4
    assert "job.json names no limits" in ran.stderr


def test_a_child_past_its_memory_limit_fails_the_job_naming_it_and_the_next_runs(
    database, tmp_path
):
    set_limit(database, 2)
    first = queue_analysis(database, tmp_path)
    worker = supervisor(database, tmp_path, limits=Limits(memory_mib=64))
    worker.prepare()
    drive(worker, ended(database, first.job))
    row = job_row(database, first.job)
    assert row["status"] == "failed"
    assert row["error"] == OVER_64_MIB or SEGV_NAMING_AN_ANALYSIS.fullmatch(
        row["error"]
    ), row["error"]
    worker.limits = Limits()
    second = queue_analysis(database, tmp_path)
    drive(worker, ended(database, second.job))
    assert job_row(database, second.job)["status"] == "done"


SEGV_UNDER_64_MIB = (
    "the analysis most likely exceeded its memory limit, SSP_WORKER_MEMORY_MIB=64: "
    "the child was killed by signal 11 (SIGSEGV) under that address-space limit"
)
OVER_64_MIB = "the analysis exceeded its memory limit, SSP_WORKER_MEMORY_MIB=64"
SEGV_NAMING_AN_ANALYSIS = re.compile(
    re.escape(SEGV_UNDER_64_MIB)
    + r"; its last line: analysis [a-z0-9_]+ exceeded its memory limit"
)


ENDED_BY = """
import errno, sys
from ssp_worker import child
ZSTD = "ZSTD compression failed: Allocation error : not enough memory"
raised = {
    "compressing": OSError(ZSTD),
    "mapping": OSError(errno.ENOMEM, "Cannot allocate memory"),
    "disk": OSError(errno.ENOSPC, "No space left on device"),
}
def run(folder, job):
    raise raised[sys.argv[2]]
child.run = run
raise SystemExit(child.ended(sys.argv[1:2]))
"""


def ended_by(folder, error):
    write_job(folder)
    return subprocess.run(
        [sys.executable, "-I", "-c", ENDED_BY, str(folder), error],
        cwd=folder,
        env=environment(folder),
        capture_output=True,
        text=True,
        timeout=120,
    )


@pytest.mark.parametrize("error", ["compressing", "mapping"])
def test_a_library_out_of_memory_ends_the_child_as_its_memory_limit(folder, error):
    ran = ended_by(folder, error)
    assert ran.returncode == MEMORY_EXCEEDED, ran.stderr[-2000:]


def test_a_file_error_that_is_not_about_memory_ends_the_child_as_itself(folder):
    ran = ended_by(folder, "disk")
    assert ran.returncode == 1
    assert "No space left on device" in ran.stderr


def test_a_child_ended_by_signal_11_fails_the_job_naming_its_memory_limit(
    database, tmp_path
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    fake = tmp_path / "segfaulting-child"
    fake.write_text("#!/bin/sh\nkill -SEGV $$\n")
    fake.chmod(0o755)
    worker = supervisor(
        database, tmp_path, limits=Limits(memory_mib=64), python=str(fake)
    )
    worker.prepare()
    drive(worker, ended(database, queued.job))
    row = job_row(database, queued.job)
    assert (row["status"], row["error"]) == ("failed", SEGV_UNDER_64_MIB)


def test_a_child_killed_for_its_cpu_time_fails_the_job_naming_the_limit(
    database, tmp_path
):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    blocked(queued)
    worker = supervisor(database, tmp_path, limits=Limits(cpu_seconds=5))
    worker.prepare()
    drive(worker, lambda: children_of(queued.folder) != [])
    os.kill(children_of(queued.folder)[0], signal.SIGXCPU)
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["error"] == (
        "the analysis exceeded its CPU limit, SSP_WORKER_CPU_SECONDS=5"
    )


def test_a_child_past_its_wall_clock_is_killed_naming_the_limit_and_the_next_runs(
    database, tmp_path
):
    set_limit(database, 2)
    first = queue_analysis(database, tmp_path)
    blocked(first)
    worker = supervisor(database, tmp_path, limits=Limits(wall_seconds=1))
    worker.prepare()
    started = time.monotonic()
    drive(worker, ended(database, first.job))
    assert 1 <= time.monotonic() - started < 30
    row = job_row(database, first.job)
    assert (row["status"], row["error"]) == (
        "failed",
        "the analysis exceeded its wall-clock limit, SSP_WORKER_WALL_SECONDS=1",
    )
    assert children_of(first.folder) == []
    worker.limits = Limits()
    second = queue_analysis(database, tmp_path)
    drive(worker, ended(database, second.job))
    assert job_row(database, second.job)["status"] == "done"


def test_job_json_carries_the_limits_the_child_sets(database, tmp_path):
    set_limit(database, 2)
    queued = queue_analysis(database, tmp_path)
    limits = Limits(cpu_seconds=11, memory_mib=1400, wall_seconds=50)
    worker = supervisor(database, tmp_path, limits=limits)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    assert job_row(database, queued.job)["status"] == "done"
    job = json.loads((queued.folder / "job.json").read_text())
    assert job["limits"] == {
        "cpu_seconds": 11,
        "memory_mib": 1400,
        "open_files": 256,
        "file_size_bytes": 2 * GIB,
    }


def test_the_limits_when_unset_are_the_measured_targets():
    assert Limits() == Limits(cpu_seconds=30, memory_mib=1536, wall_seconds=60)
    assert LIMITS["open_files"] == 256


def test_the_default_limits_carry_every_analysis_over_ten_times_the_archive(tmp_path):
    folder = tmp_path / "analysis"
    nets = (fixed_series()["daily_pnl"] * 10)[:680]
    market = fixed_market()
    write_view(folder, daily_view(nets, capital=5_000_000, sessions=248.0))
    table = tmp_path / "NIFTY.parquet"
    write_market(table, market)
    write_job(
        folder,
        analyses=FULL,
        limits=Limits().for_child(),
        market={"name": "NIFTY", "path": str(table), "closed": []},
    )
    ran = run_child(folder)
    assert ran.returncode == 0, ran.stderr[-400:]
    report = json.loads((folder / "report.json").read_text())
    assert (report["status"], report["failed"]) == ("complete", [])


SPIN = """
import json, math, resource, sys
from pathlib import Path
from ssp_worker import child
from ssp_worker.analyses import ANALYSES, Analysis
def spinning(view, rng, parameters):
    while True:
        pass
folder = Path(sys.argv[1])
job = json.loads((folder / "job.json").read_text())
used = resource.getrusage(resource.RUSAGE_SELF)
job["limits"]["cpu_seconds"] = math.ceil(used.ru_utime + used.ru_stime) + 1
child.apply_limits(job["limits"])
spin = Analysis("spinning", ("spinning.value",), ("spinning",), (), spinning)
child.run(folder, job, {**ANALYSES, "spinning": spin})
"""


def test_an_analysis_past_the_cpu_limit_fails_alone_and_the_report_is_still_written(
    folder,
):
    write_job(folder, analyses=("dependence", "spinning", "stability"))
    ran = subprocess.run(
        [sys.executable, "-I", "-c", SPIN, str(folder)],
        cwd=folder,
        env=environment(folder),
        capture_output=True,
        text=True,
        timeout=120,
    )
    assert ran.returncode == 0, ran.stderr[-2000:]
    report = json.loads((folder / "report.json").read_text())
    assert report["status"] == "partial"
    assert report["failed"] == ["spinning", "stability"]
    assert report["items"]["dependence.loss_after_loss"]["value"] is not None
    assert report["items"]["spinning.value"]["error"].startswith(
        "CpuExceeded: the analysis exceeded its CPU limit, SSP_WORKER_CPU_SECONDS="
    )
    left = report["items"]["stability.cusum"]["error"]
    assert left.startswith("CpuExceeded: not run: the job reached its CPU limit")
    assert report["missing"]["tables"] == ["spinning", "stability_rolling"]
