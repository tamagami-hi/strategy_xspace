from dataclasses import dataclass, field
from datetime import date, timedelta
from hashlib import sha256
from pathlib import Path

from tools.fyers.files import read_json, write_json
from tools.fyers.ist import day_end, day_start
from tools.fyers.kept import Kept
from tools.fyers.moved import moved_text
from tools.fyers.rawstore import relative

RECORDS = "fno"
RULES = "1"


@dataclass(frozen=True)
class Range:
    first: date
    last: date

    def covers(self, other: "Range") -> bool:
        return self.first <= other.first and other.last <= self.last

    def touches(self, other: "Range") -> bool:
        return self.first <= other.last and other.first <= self.last

    def meets(self, item: Kept) -> bool:
        return item.start <= day_end(self.last) and item.end >= day_start(self.first)


ONE_DAY = timedelta(days=1)


def without(span: Range, held: list[Range]) -> list[Range]:
    found, first = [], span.first
    for other in sorted(held, key=lambda other: other.first):
        if other.last < first or other.first > span.last:
            continue
        if other.first > first:
            found.append(Range(first, other.first - ONE_DAY))
        first = other.last + ONE_DAY
    if first <= span.last:
        found.append(Range(first, span.last))
    return found


@dataclass(frozen=True)
class Answer:
    item: Kept
    place: int
    file: str
    candles: int


@dataclass(frozen=True)
class Part:
    span: Range
    answers: str
    log_to: int
    days: tuple[date, ...] = ()
    futures: tuple[date, ...] = ()
    older: dict[date, str] = field(default_factory=dict)
    beyond: tuple[date, ...] = ()
    unread: tuple[str, ...] = ()


def record_path(root: Path, exchange: str, folder: str, year: int) -> Path:
    key = f"{RECORDS}/{exchange}/{folder}/{year}"
    return root / "_state" / relative(key, ".json")


def digest_of(answers: list[Answer], since: dict[str, date], span: Range) -> str:
    lines = [
        f"{a.item.key} {a.place} {since.get(a.item.key, '')}{moved_text(a.item)}"
        for a in answers
        if span.meets(a.item)
    ]
    return sha256("\n".join([RULES, *sorted(lines)]).encode()).hexdigest()


def dates(texts: list[str]) -> tuple[date, ...]:
    return tuple(map(date.fromisoformat, texts))


def part_of(held: dict) -> Part:
    return Part(
        Range(*dates([held["from"], held["to"]])),
        held["answers"],
        held["log_to"],
        dates(held["days"]),
        dates(held["futures"]),
        {date.fromisoformat(day): why for day, why in held["older"].items()},
        dates(held["beyond"]),
        tuple(held["unread"]),
    )


def record_of(part: Part) -> dict:
    return {
        "from": f"{part.span.first}",
        "to": f"{part.span.last}",
        "answers": part.answers,
        "log_to": part.log_to,
        "days": [f"{day}" for day in part.days],
        "futures": [f"{day}" for day in part.futures],
        "older": {f"{day}": why for day, why in part.older.items()},
        "beyond": [f"{day}" for day in part.beyond],
        "unread": list(part.unread),
    }


def parts_in(path: Path) -> list[Part]:
    record = read_json(path)
    return [] if record is None else [part_of(held) for held in record["parts"]]


def keep_part(path: Path, part: Part) -> None:
    others = [held for held in parts_in(path) if not part.span.covers(held.span)]
    write_json(path, {"parts": [record_of(held) for held in [*others, part]]})
