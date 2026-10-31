import logging
import os
import queue
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

import pytest

from ssp_worker.__main__ import REQUIRED, ConfigError, main, read_config, run
from ssp_worker.supervisor import Limits

INCOMPLETE = "worker configuration incomplete"
WAITING = "worker waiting for jobs"
STOPPED = "worker stopped"
COMPLETE = {
    "SSP_DATABASE_URL": "postgres://ssp@ssp-postgres/strategy_space",
    "SSP_APP_DATA_DIR": "/app/data",
}


def stopped_event():
    stop = threading.Event()
    stop.set()
    return stop


def test_nothing_set_lists_both_required_names():
    config = read_config({})
    assert REQUIRED == ("SSP_DATABASE_URL", "SSP_APP_DATA_DIR")
    assert config.missing == REQUIRED
    assert not config.complete


def test_a_blank_value_counts_as_missing():
    config = read_config({"SSP_DATABASE_URL": "  ", "SSP_APP_DATA_DIR": "/app/data"})
    assert config.missing == ("SSP_DATABASE_URL",)


def test_the_analysis_limit_is_a_whole_number_from_1_and_2_when_unset():
    assert read_config(COMPLETE).analysis_jobs == 2
    assert read_config(COMPLETE | {"SSP_MAX_ANALYSIS_JOBS": " 3 "}).analysis_jobs == 3
    for text in ("0", "-1", "two", "1.5"):
        with pytest.raises(ConfigError, match=f"SSP_MAX_ANALYSIS_JOBS .*: {text}"):
            read_config(COMPLETE | {"SSP_MAX_ANALYSIS_JOBS": text})


def test_the_worker_s_limits_are_whole_numbers_from_1_and_the_targets_when_unset():
    assert read_config(COMPLETE).limits == Limits()
    set_all = {
        "SSP_WORKER_CPU_SECONDS": "45",
        "SSP_WORKER_MEMORY_MIB": "1536",
        "SSP_WORKER_WALL_SECONDS": "90",
    }
    assert read_config(COMPLETE | set_all).limits == Limits(45, 1536, 90)
    for name in set_all:
        with pytest.raises(ConfigError, match=f"{name} is not a whole number from 1"):
            read_config(COMPLETE | {name: "0"})


def test_the_configuration_names_the_database_and_the_data_folder():
    config = read_config(COMPLETE)
    assert config.database_url == COMPLETE["SSP_DATABASE_URL"]
    assert config.data_dir == Path("/app/data")


def test_an_invalid_limit_stops_the_worker_with_exit_2(monkeypatch, caplog):
    monkeypatch.setenv("SSP_MAX_ANALYSIS_JOBS", "none")
    assert main(stop=stopped_event()) == 2
    assert "worker configuration invalid" in caplog.text


def test_both_set_is_complete():
    config = read_config(COMPLETE)
    assert config.missing == ()
    assert config.complete


def test_unconfigured_it_logs_both_acceptance_lines_in_order(caplog):
    caplog.set_level(logging.INFO)
    run(read_config({}), stopped_event(), logging.getLogger("ssp_worker"))
    messages = [record.getMessage() for record in caplog.records]
    assert messages == [
        f"{INCOMPLETE}: SSP_DATABASE_URL, SSP_APP_DATA_DIR",
        WAITING,
        STOPPED,
    ]


def test_configured_it_only_waits(caplog):
    caplog.set_level(logging.INFO)
    run(read_config(COMPLETE), stopped_event(), logging.getLogger("ssp_worker"))
    messages = [record.getMessage() for record in caplog.records]
    assert messages == [WAITING, STOPPED]


def test_main_returns_zero_once_stopped():
    assert main(stop=stopped_event()) == 0


def pump(stream, lines):
    for line in stream:
        lines.put(line)


def read_until(stream, text, seconds):
    lines = queue.Queue()
    threading.Thread(target=pump, args=(stream, lines), daemon=True).start()
    seen = []
    deadline = time.monotonic() + seconds
    while not any(text in line for line in seen):
        left = deadline - time.monotonic()
        assert left > 0, f"no line containing {text!r}; saw {seen!r}"
        try:
            seen.append(lines.get(timeout=left))
        except queue.Empty:
            pass
    return seen


def test_the_module_prints_both_lines_and_exits_cleanly_on_sigterm():
    worker = subprocess.Popen(
        [sys.executable, "-m", "ssp_worker"],
        env={"PATH": os.environ.get("PATH", "")},
        stderr=subprocess.PIPE,
        stdout=subprocess.DEVNULL,
        text=True,
    )
    try:
        seen = read_until(worker.stderr, WAITING, 10)
        assert any(INCOMPLETE in line for line in seen), seen
        worker.send_signal(signal.SIGTERM)
        assert worker.wait(timeout=5) == 0
    finally:
        if worker.poll() is None:
            worker.kill()
        worker.stderr.close()
