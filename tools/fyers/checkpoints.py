import json
import os
import sqlite3
import threading
from array import array
from collections.abc import Iterator, Mapping
from pathlib import Path

READ_BYTES = 512
EXPIRY_LISTS = "lists/expiries/"
SCHEMA = "create table kept (key integer primary key, last integer, first integer)"
KEEP = """
insert into kept values (?, ?, null) on conflict (key)
do update set first = coalesce(first, last), last = excluded.last
"""


def entry_of(line: bytes) -> dict | None:
    try:
        entry = json.loads(line.decode())
    except ValueError:
        return None
    usable = isinstance(entry, dict) and "key" in entry and "file" in entry
    return entry if usable else None


class Entries:
    def __init__(self, kept: "Checkpoints") -> None:
        self.kept = kept

    def __len__(self) -> int:
        return len(self.kept)

    def __iter__(self) -> Iterator[dict]:
        return (entry for _, entry in self.kept.placed())


class Checkpoints(Mapping):
    def __init__(self, path: Path) -> None:
        self.path = path
        self.lock = threading.Lock()
        self.log = None
        self.read_to = 0
        self.own = array("q")
        self.expiry_places = array("q")
        self.moved: dict[int, tuple[int, int]] = {}
        self.places = sqlite3.connect(
            ":memory:", check_same_thread=False, isolation_level=None
        )
        self.places.execute("pragma journal_mode = off")
        self.places.execute(SCHEMA)
        if path.is_file():
            self.load()

    def load(self) -> None:
        self.log = self.path.open("rb")
        self.places.execute("begin")
        self.places.executemany(KEEP, self.scanned())
        self.places.execute("commit")
        again = "select key, first, last from kept where first is not null"
        self.moved = {
            key: (first, last) for key, first, last in self.places.execute(again)
        }

    def scanned(self) -> Iterator[tuple[int, int]]:
        place = 0
        for line in self.log:
            entry = entry_of(line)
            if entry is None and not line.endswith(b"\n"):
                break
            if entry is not None:
                key = entry["key"]
                if key.startswith(EXPIRY_LISTS):
                    self.expiry_places.append(place)
                yield hash(key), place
            place += len(line)
        self.read_to = place

    def added(self, key: str, place: int) -> None:
        with self.lock:
            if self.log is None:
                self.log = self.path.open("rb")
            self.places.execute(KEEP, (hash(key), place))
            first, last = self.places.execute(
                "select first, last from kept where key = ?", (hash(key),)
            ).fetchone()
            if first is not None:
                self.moved[hash(key)] = (first, last)
            if key.startswith(EXPIRY_LISTS):
                self.expiry_places.append(place)
            self.own.append(place)

    def line_at(self, place: int) -> dict | None:
        line = b""
        while b"\n" not in line:
            more = os.pread(self.log.fileno(), READ_BYTES, place + len(line))
            if not more:
                break
            line += more
        return entry_of(line.split(b"\n", 1)[0])

    def lines(self) -> Iterator[tuple[int, dict]]:
        place = 0
        if self.read_to:
            with self.path.open("rb") as log:
                for line in log:
                    if place >= self.read_to:
                        break
                    entry = entry_of(line)
                    if entry is not None:
                        yield place, entry
                    place += len(line)
        for place in tuple(self.own):
            yield place, self.line_at(place)

    def newest(self, place: int, entry: dict | None) -> dict | None:
        if entry is None or not self.moved:
            return entry
        moved = self.moved.get(hash(entry["key"]))
        if moved is None:
            return entry
        first, last = moved
        return self.line_at(last) if place == first else None

    def placed(self) -> Iterator[tuple[int, dict]]:
        for place, line in self.lines():
            entry = self.newest(place, line)
            if entry is not None:
                yield place, entry

    def at(self, places) -> Iterator[tuple[int, dict]]:
        for place in places:
            entry = self.newest(place, self.line_at(place))
            if entry is not None:
                yield place, entry

    def expiry_lists(self, underlying: str) -> Iterator[dict]:
        wanted = f"{EXPIRY_LISTS}{underlying}/"
        for _, entry in self.at(tuple(self.expiry_places)):
            if entry["key"].startswith(wanted):
                yield entry

    def __getitem__(self, key: str) -> dict:
        with self.lock:
            found = self.places.execute(
                "select last from kept where key = ?", (hash(key),)
            ).fetchone()
        entry = None if found is None else self.line_at(found[0])
        if entry is None or entry["key"] != key:
            raise KeyError(key)
        return entry

    def __iter__(self) -> Iterator[str]:
        return (entry["key"] for _, entry in self.placed())

    def __len__(self) -> int:
        with self.lock:
            return self.places.execute("select count(*) from kept").fetchone()[0]

    def values(self) -> Entries:
        return Entries(self)
