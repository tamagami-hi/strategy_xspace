import json
import os
import sqlite3
import threading
from array import array
from collections.abc import Iterator, Mapping
from pathlib import Path

READ_BYTES = 512
EXPIRY_LISTS = "lists/expiries/"
SCHEMA = """
create table kept (hash integer primary key, place integer, later integer);
create table shared (hash integer, place integer);
create trigger seen_again after update on kept
begin insert into shared values (new.hash, new.later); end;
"""
KEEP = """
insert into kept values (?, ?, null)
on conflict (hash) do update set later = excluded.place
"""
SHARED = """
select hash, place from kept where later is not null
union all select hash, place from shared order by place
"""
FIND = "select place from kept where hash = ?"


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
        self.shared: set[int] = set()
        self.moved: dict[str, tuple[int, int]] = {}
        self.places = sqlite3.connect(
            ":memory:", check_same_thread=False, isolation_level=None
        )
        self.places.execute("pragma journal_mode = off")
        self.places.executescript(SCHEMA)
        if path.is_file():
            self.load()

    def load(self) -> None:
        self.log = self.path.open("rb")
        self.places.execute("begin")
        self.places.executemany(KEEP, self.scanned())
        self.places.execute("commit")
        for hashed, place in self.places.execute(SHARED):
            self.shared.add(hashed)
            self.move(self.line_at(place)["key"], place)
        self.places.execute("delete from shared")

    def move(self, key: str, place: int) -> None:
        first, _ = self.moved.get(key, (place, place))
        self.moved[key] = (first, place)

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
            before = self.places.execute(FIND, (hash(key),)).fetchone()
            if before is None:
                self.places.execute(KEEP, (hash(key), place))
            else:
                if hash(key) not in self.shared:
                    self.shared.add(hash(key))
                    self.move(self.line_at(before[0])["key"], before[0])
                self.move(key, place)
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
        moved = self.moved.get(entry["key"])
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

    def place_of(self, key: str) -> int | None:
        with self.lock:
            if hash(key) in self.shared:
                return self.moved[key][1] if key in self.moved else None
            found = self.places.execute(FIND, (hash(key),)).fetchone()
        return None if found is None else found[0]

    def __getitem__(self, key: str) -> dict:
        entry = None if (place := self.place_of(key)) is None else self.line_at(place)
        if entry is None or entry["key"] != key:
            raise KeyError(key)
        return entry

    def __iter__(self) -> Iterator[str]:
        return (entry["key"] for _, entry in self.placed())

    def __len__(self) -> int:
        with self.lock:
            hashes = self.places.execute("select count(*) from kept").fetchone()[0]
            return hashes - len(self.shared) + len(self.moved)

    def values(self) -> Entries:
        return Entries(self)
