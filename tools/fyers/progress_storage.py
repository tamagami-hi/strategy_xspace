import os
import threading
from collections.abc import Callable, Iterator
from datetime import datetime
from pathlib import Path

from tools.fyers.ist import IST
from tools.fyers.ladder import STEPS

try:
    from compression import zstd
except ImportError:
    zstd = None

EVERY_SECONDS = 600.0
IDLE_SECONDS = 1.0
SAMPLE_EVERY = 100
HEAD_BYTES = 18
PARTIAL = ".partial"


def frame_size(path: Path) -> int | None:
    if zstd is None:
        return None
    try:
        with path.open("rb") as file:
            return zstd.get_frame_info(file.read(HEAD_BYTES)).decompressed_size
    except (OSError, ValueError, zstd.ZstdError):
        return None


def files(root: Path) -> Iterator[tuple[Path, int]]:
    folders = [root]
    while folders:
        try:
            entries = os.scandir(folders.pop())
        except OSError:
            continue
        with entries:
            for entry in entries:
                if entry.is_dir(follow_symlinks=False):
                    folders.append(Path(entry.path))
                elif entry.is_file(follow_symlinks=False) and not entry.name.endswith(
                    PARTIAL
                ):
                    try:
                        yield (
                            Path(entry.path),
                            entry.stat(follow_symlinks=False).st_size,
                        )
                    except OSError:
                        continue


def measure(
    out: Path,
    now: datetime,
    plain_size: Callable[[Path], int | None] = frame_size,
    sample_every: int = SAMPLE_EVERY,
) -> dict:
    raw_bytes = raw_files = sampled = sampled_plain = 0
    for path, size in files(out / "_raw"):
        if raw_files % sample_every == 0:
            plain = plain_size(path)
            if plain is not None:
                sampled, sampled_plain = sampled + size, sampled_plain + plain
        raw_bytes, raw_files = raw_bytes + size, raw_files + 1
    day_bytes = day_files = 0
    for step in STEPS:
        for _, size in files(out / step.name):
            day_bytes, day_files = day_bytes + size, day_files + 1
    return {
        "at": now.astimezone(IST).isoformat(timespec="seconds"),
        "raw_bytes": raw_bytes,
        "raw_files": raw_files,
        "raw_plain_bytes": round(raw_bytes * sampled_plain / sampled)
        if sampled
        else None,
        "day_bytes": day_bytes,
        "day_files": day_files,
    }


class Storage:
    def __init__(self, out: Path) -> None:
        self.out = out
        self.latest: dict | None = None

    def run(self, wanted: Callable[[], bool], stopped: threading.Event) -> None:
        while not stopped.is_set():
            if not wanted():
                stopped.wait(IDLE_SECONDS)
                continue
            self.latest = measure(self.out, datetime.now(IST))
            stopped.wait(EVERY_SECONDS)
