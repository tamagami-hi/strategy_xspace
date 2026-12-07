import multiprocessing
import os
import subprocess
import sys
import time
from datetime import datetime
from pathlib import Path

from test_fyers_progress import CHECKOUT, NOW, Plain, small_store
from tools.fyers import progress_storage
from tools.fyers.ist import IST
from tools.fyers.progress_days import Progress
from tools.fyers.progress_storage import Storage, measure

HERE = Path(__file__).resolve().parent
STARTED = datetime(2026, 12, 7, 9, 0, tzinfo=IST)
ENDED = datetime(2026, 12, 7, 13, 30, tzinfo=IST)
LOWEST_PRIORITY = 19
TOLD = "fail"
WALKING = "walking"
STAY_SECONDS = 300
EXIT_CODE = 3
STOP_SECONDS = 10
START_SECONDS = 30
EXIT_SCRIPT = """
import sys, threading
from pathlib import Path
from tools.fyers.progress_storage import Storage
from test_fyers_progress_storage import slow_walk
storage = Storage(Path(sys.argv[1]), walk=slow_walk)
threading.Thread(target=storage.run, args=(lambda: True, threading.Event()), daemon=True).start()
sys.stdin.read()
"""


class Unstartable:
    def start(self) -> None:
        raise EOFError("unexpected EOF")


class EndedForkserver:
    def Pipe(self, duplex: bool):
        return multiprocessing.Pipe(duplex)

    def Process(self, **kwargs) -> Unstartable:
        return Unstartable()


def raw_files(out: Path, *names: str) -> Path:
    folder = out / "_raw" / "1MIN" / "history"
    folder.mkdir(parents=True, exist_ok=True)
    for name in names:
        (folder / name).write_bytes(b"z" * 10)
    return out


def whose(out: Path, clock) -> dict:
    return {"pid": os.getpid(), "nice": os.nice(0)}


def walk_unless_told(out: Path, clock) -> dict:
    told = out / TOLD
    if told.exists() and told.read_text() == "die":
        os._exit(EXIT_CODE)
    if told.exists():
        raise OSError("the disk went away")
    return measure(out, clock)


def slow_walk(out: Path, clock) -> dict:
    (out / WALKING).write_text(str(os.getpid()))
    time.sleep(STAY_SECONDS)
    return {}


def alive(pid: int) -> bool:
    try:
        stat = Path(f"/proc/{pid}/stat").read_text()
    except FileNotFoundError:
        return False
    return stat.rsplit(")", 1)[1].split()[0] != "Z"


def test_a_count_is_stamped_when_its_walk_ends(tmp_path):
    out = raw_files(tmp_path / "out", "a.json.zst", "b.json.zst")
    read: list[Path] = []
    stamped: list[int] = []

    def plain(path: Path) -> int:
        read.append(path)
        return 60

    def clock() -> datetime:
        stamped.append(len(read))
        return (STARTED, ENDED)[len(stamped) - 1]

    found = measure(out, clock, plain_size=plain, sample_every=1)
    assert stamped == [0, 2]
    assert found["started"] == "2026-12-07T09:00:00+05:30"
    assert found["at"] == "2026-12-07T13:30:00+05:30"
    assert found["raw_files"] == 2


def test_a_count_runs_in_a_process_of_its_own_at_the_lowest_priority(tmp_path):
    storage = Storage(tmp_path, walk=whose)
    storage.count()
    assert storage.failed is None
    assert storage.latest["pid"] != os.getpid()
    assert storage.latest["nice"] == LOWEST_PRIORITY


def test_a_failed_count_keeps_the_last_figures_and_says_why(tmp_path):
    out = raw_files(small_store(tmp_path / "out"), "a.json.zst")
    storage = Storage(out, walk=walk_unless_told)
    storage.count()
    figures = storage.latest
    assert figures["raw_files"] == 1
    assert storage.failed is None
    (out / TOLD).write_text("raise")
    storage.count()
    assert storage.latest == figures
    assert "the disk went away" in storage.failed["why"]
    progress = Progress(out, Plain)
    progress.storage = storage
    snap = progress.snapshot(NOW)
    assert snap["storage"] == figures
    assert snap["storage_failed"] == storage.failed
    (out / TOLD).write_text("die")
    storage.count()
    assert storage.latest == figures
    assert f"exit code {EXIT_CODE}" in storage.failed["why"]
    (out / TOLD).unlink()
    storage.count()
    assert storage.failed is None
    assert storage.latest["at"] >= figures["at"]


def test_a_count_whose_process_cannot_start_keeps_the_figures_and_says_so(
    tmp_path, monkeypatch
):
    out = raw_files(tmp_path / "out", "a.json.zst")
    storage = Storage(out)
    storage.count()
    figures = storage.latest
    monkeypatch.setattr(progress_storage, "FORKSERVER", EndedForkserver())
    storage.count()
    assert storage.latest == figures
    assert "did not start" in storage.failed["why"]


def test_the_server_stops_at_once_and_ends_a_count_still_walking(tmp_path):
    out = tmp_path / "out"
    out.mkdir()
    env = {**os.environ, "PYTHONPATH": os.pathsep.join((str(CHECKOUT), str(HERE)))}
    server = subprocess.Popen(
        [sys.executable, "-B", "-c", EXIT_SCRIPT, str(out)],
        cwd=CHECKOUT,
        env=env,
        stdin=subprocess.PIPE,
    )
    try:
        deadline = time.monotonic() + START_SECONDS
        while not (out / WALKING).exists():
            assert server.poll() is None, "the server ended before the count began"
            assert time.monotonic() < deadline, "the count never started"
            time.sleep(0.1)
        time.sleep(0.2)
        walker = int((out / WALKING).read_text())
        assert alive(walker)
        server.stdin.close()
        try:
            code = server.wait(timeout=STOP_SECONDS)
        except subprocess.TimeoutExpired:
            code = None
        assert code == 0
        deadline = time.monotonic() + STOP_SECONDS
        while alive(walker) and time.monotonic() < deadline:
            time.sleep(0.1)
        assert not alive(walker)
    finally:
        server.kill()
