import re
import threading
import time
from collections.abc import Iterator
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import Protocol

from tools.fyers.checkpoints import Checkpoints, Entries
from tools.fyers.files import append_line, lines_of

SEGMENT = re.compile(r"^[A-Za-z0-9:&._-]+$")
SYNC_SECONDS = 1.0


class RawError(Exception):
    pass


class Codec(Protocol):
    suffix: str

    def compress(self, data: bytes) -> bytes: ...

    def decompress(self, data: bytes) -> bytes: ...


class Zstd:
    suffix = ".zst"

    def __init__(self) -> None:
        try:
            from compression import zstd
        except ImportError:
            raise RawError(
                "keeping _raw needs Python 3.14's compression.zstd"
            ) from None
        self.module = zstd

    def compress(self, data: bytes) -> bytes:
        return self.module.compress(data)

    def decompress(self, data: bytes) -> bytes:
        try:
            return self.module.decompress(data)
        except self.module.ZstdError as error:
            raise ValueError(f"unreadable zstd data: {error}") from None


def relative(key: str, extension: str) -> PurePosixPath:
    segments = key.split("/")
    for segment in segments:
        if not SEGMENT.fullmatch(segment) or set(segment) == {"."}:
            raise ValueError(f"unsafe key {key!r}")
    *folders, name = [segment.replace(":", "_") for segment in segments]
    return PurePosixPath(*folders, f"{name}{extension}")


@dataclass(frozen=True)
class Kept:
    key: str
    file: str
    s: str | None
    candles: int


class Raw:
    def __init__(self, out: Path, codec: Codec) -> None:
        self.root = out / "_raw"
        self.log = out / "_state" / "checkpoints.jsonl"
        self.codec = codec
        self.loading = threading.Lock()
        self.loaded: Checkpoints | None = None
        self.synced_at = float("-inf")

    @property
    def done(self) -> Checkpoints:
        with self.loading:
            if self.loaded is None:
                self.loaded = Checkpoints(self.log)
            return self.loaded

    def path(self, key: str, extension: str = ".json") -> Path:
        return self.root / relative(key, extension + self.codec.suffix)

    def write(self, path: Path, data: bytes) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        partial = path.with_name(path.name + ".partial")
        partial.write_bytes(self.codec.compress(data))
        partial.replace(path)

    def data(self, file: str) -> bytes | None:
        try:
            packed = (self.root / file).read_bytes()
        except FileNotFoundError:
            return None
        return self.codec.decompress(packed)

    def text(self, key: str) -> str | None:
        entry = self.done.get(key)
        data = None if entry is None else self.data(entry["file"])
        return None if data is None else data.decode("utf-8")

    def status(self, key: str) -> str | None:
        entry = self.done.get(key)
        return entry.get("s") if entry is not None else None

    def keep(self, key: str, text: str, s: str | None, candles: int) -> Kept:
        path = self.path(key)
        done = self.done
        self.write(path, text.encode("utf-8"))
        kept = Kept(key, str(path.relative_to(self.root)), s, candles)
        now = time.monotonic()
        due = now - self.synced_at >= SYNC_SECONDS
        place = append_line(self.log, kept.__dict__, sync=due)
        if due:
            self.synced_at = now
        done.added(key, place)
        return kept

    def keep_file(self, key: str, extension: str, data: bytes) -> Path:
        path = self.path(key, extension)
        self.write(path, data)
        return path

    def read_file(self, path: Path) -> bytes:
        return self.codec.decompress(path.read_bytes())

    def entries(self) -> Entries:
        return self.done.values()

    def expiry_lists(self, underlying: str) -> Iterator[dict]:
        return self.done.expiry_lists(underlying)

    def candles(self, key: str) -> int:
        entry = self.done.get(key)
        return entry.get("candles", 0) if entry is not None else 0


@dataclass(frozen=True)
class ErrorLog:
    path: Path

    def record(self, key: str, code: int | None, message: str) -> None:
        append_line(
            self.path, {"key": key, "code": code, "message": message}, sync=False
        )

    def entries(self) -> Iterator[dict]:
        return lines_of(self.path)


STORE_FOLDERS = ("_raw", "_coverage", "_state")


def prepare(out: Path, timeframes: tuple[str, ...]) -> list[Path]:
    made = [out / name for name in (*timeframes, *STORE_FOLDERS)]
    for folder in made:
        folder.mkdir(parents=True, exist_ok=True)
    return made
