import json
import os
import threading
from collections.abc import Iterator
from pathlib import Path


def write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    writer = f"{os.getpid()}-{threading.get_ident()}"
    partial = path.with_name(f"{path.name}.{writer}.partial")
    partial.write_text(text)
    os.replace(partial, path)


def write_json(path: Path, value: object) -> None:
    write_text(path, json.dumps(value))


def append_line(path: Path, value: object, sync: bool = True) -> int:
    path.parent.mkdir(parents=True, exist_ok=True)
    line = (json.dumps(value) + "\n").encode()
    with path.open("ab+") as log:
        torn = b""
        if os.path.getsize(path) > 0:
            log.seek(-1, os.SEEK_END)
            torn = b"" if log.read(1) == b"\n" else b"\n"
        log.write(torn + line)
        log.flush()
        if sync:
            os.fsync(log.fileno())
        return log.tell() - len(line)


def lines_of(path: Path) -> Iterator[dict]:
    if not path.is_file():
        return
    with path.open("rb") as log:
        for line in log:
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            if isinstance(entry, dict):
                yield entry


def read_lines(path: Path) -> list[dict]:
    return list(lines_of(path))


def read_json(path: Path) -> dict | None:
    try:
        value = json.loads(path.read_text())
    except (OSError, ValueError):
        return None
    return value if isinstance(value, dict) else None
