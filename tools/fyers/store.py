import json
import re
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from tools.fyers.files import append_line, read_lines, write_json

SEGMENT = re.compile(r"^[A-Za-z0-9:&._-]+$")
CHECKPOINTS = "checkpoints.jsonl"


def file_for(key: str) -> PurePosixPath:
    segments = key.split("/")
    for segment in segments:
        if not SEGMENT.fullmatch(segment) or set(segment) == {"."}:
            raise ValueError(f"unsafe checkpoint key {key!r}")
    *folders, name = [segment.replace(":", "_") for segment in segments]
    return PurePosixPath("raw", *folders, f"{name}.json")


class Checkpoints:
    def __init__(self, root: Path) -> None:
        self.root = root
        self.log = root / CHECKPOINTS
        self.done = {
            entry["key"]: entry for entry in read_lines(self.log) if "key" in entry
        }

    def answer(self, key: str) -> dict | None:
        entry = self.done.get(key)
        if entry is None:
            return None
        try:
            return json.loads((self.root / entry["file"]).read_text())
        except (FileNotFoundError, json.JSONDecodeError):
            return None

    def keep(self, key: str, body: dict) -> None:
        relative = file_for(key)
        write_json(self.root / relative, body)
        candles = body.get("candles")
        entry = {
            "key": key,
            "file": str(relative),
            "s": body.get("s"),
            "candles": len(candles) if isinstance(candles, list) else 0,
        }
        append_line(self.log, entry)
        self.done[key] = entry

    def entries(self) -> list[dict]:
        return list(self.done.values())


@dataclass(frozen=True)
class ErrorLog:
    path: Path

    def record(self, key: str, code: int | None, message: str) -> None:
        append_line(self.path, {"key": key, "code": code, "message": message})

    def entries(self) -> list[dict]:
        return read_lines(self.path)
