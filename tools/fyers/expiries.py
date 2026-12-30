from collections.abc import Callable, Iterator
from dataclasses import dataclass, field
from datetime import date, timedelta
from hashlib import sha256
from itertools import pairwise
from pathlib import Path

from tools.fyers.chain import (
    NO_SPOT,
    Book,
    Day,
    Read,
    chain_at,
    listed_by,
    read_kept,
)
from tools.fyers.chainfile import ChainFrame, ChainHeader, encode_chain
from tools.fyers.dayrows import HOLD_BYTES, DayRows
from tools.fyers.files import read_json, write_json
from tools.fyers.greeks import AGAIN
from tools.fyers.groups import Group
from tools.fyers.ist import day_end, day_start, days, ist_day
from tools.fyers.kept import (
    ANY_GREEK,
    Kept,
    Seen,
    inside,
    is_option,
    preferred,
    readable_rows,
)
from tools.fyers.ladder import Step
from tools.fyers.moved import Expiries, moved_text
from tools.fyers.ownfiles import OwnFiles
from tools.fyers.rawstore import Codec, Raw, relative

ONE_DAY = timedelta(days=1)
EXPIRY = "EXPIRY"
RECORDS = "expiries"
UNKEPT = "no option answer of it is kept"
EMPTY_ANSWERS = "none of its kept answers holds a candle"
QUIET = "no strike of its axis has a candle that day"
OF_OTHERS = "the file there is of another source"
UNLISTED = "no strike of the expiry had a candle by the first spot candle"
Missed = dict[str, dict[date, list[date]]]


@dataclass(frozen=True)
class Work:
    raw: Raw
    out: Path
    group: Group
    step: Step
    files: OwnFiles
    say: Callable[[str], None]
    hold_bytes: int

    @property
    def place(self) -> str:
        return f"{self.group.exchange}/{self.group.folder}"

    @property
    def named(self) -> str:
        return f"{self.step.name} {EXPIRY} {self.group.exchange} {self.group.name}"

    def path(self, day: date, expiry: date) -> Path:
        key = f"{self.step.name}/{EXPIRY}/{self.place}/{day:%Y}/{day}/{expiry}"
        return self.out / relative(key, f".bin{self.files.codec.suffix}")

    def record_path(self, expiry: date) -> Path:
        return (
            self.out / "_state" / relative(f"{RECORDS}/{self.place}/{expiry}", ".json")
        )

    def spill_folder(self, name: str) -> Path:
        key = f"{self.step.name}/{EXPIRY}/{self.place}/{name}"
        return self.out / "_state" / "spill" / relative(key, "")


@dataclass(frozen=True)
class Task:
    expiry: date
    first: date
    last: date
    answers: list[Kept]
    contracts: dict[str, tuple[int, str]]
    digest: str


@dataclass(frozen=True)
class Written:
    days: list[date]
    missed: dict[str, list[date]] = field(default_factory=dict)
    answers: int = 0


@dataclass(frozen=True)
class Outcome:
    written: int
    kept: int
    removed: int


def digest_of(raw: Raw, before: date, items: list[Kept]) -> str:
    lines = sorted(f"{k.key} {raw.done.place_of(k.key)}{moved_text(k)}" for k in items)
    return sha256("\n".join([before.isoformat(), *lines]).encode()).hexdigest()


def tasks_of(
    work: Work, read: Read, span: tuple[date, date], missed: Missed
) -> list[Task]:
    spots = [k for k in read.mine if k.expiry is None]
    answers: dict[date, list[Kept]] = {}
    for item in filter(is_option, read.mine):
        answers.setdefault(item.expiry, []).append(item)
    found = []
    for before, expiry in pairwise(read.expiries.known):
        held = answers.get(expiry, [])
        begun = ist_day(min((k.start for k in held), default=day_start(span[0])))
        first, last = max(span[0], begun), min(span[1], before)
        if first > last:
            continue
        if not any(work.raw.candles(k.key) for k in held):
            missed.setdefault(EMPTY_ANSWERS if held else UNKEPT, {})[expiry] = []
            continue
        needed = [*held, *inside(spots, begun, before)]
        digest = digest_of(work.raw, before, needed)
        found.append(Task(expiry, first, last, held, read.contracts[expiry], digest))
    return found


def up_to_date(work: Work, task: Task) -> Written | None:
    record = read_json(work.record_path(task.expiry))
    if record is None or record["answers"] != task.digest:
        return None
    if record["from"] > f"{task.first}" or record["to"] < f"{task.last}":
        return None

    def asked(days: list[str]) -> list[date]:
        dates = map(date.fromisoformat, days)
        return [day for day in dates if task.first <= day <= task.last]

    days = asked(record["days"])
    if not all(work.path(day, task.expiry).is_file() for day in days):
        return None
    missed = {reason: asked(gone) for reason, gone in record["missed"].items()}
    return Written(days, {reason: gone for reason, gone in missed.items() if gone})


def keep_record(work: Work, task: Task, written: Written) -> None:
    record = {
        "answers": task.digest,
        "from": f"{task.first}",
        "to": f"{task.last}",
        "days": [f"{day}" for day in written.days],
        "missed": {k: [f"{day}" for day in v] for k, v in written.missed.items()},
    }
    write_json(work.record_path(task.expiry), record)


def answer_rows(work: Work, item: Kept, until: int) -> list:
    if work.raw.candles(item.key) == 0:
        return []
    last = None if item.endpoint == AGAIN else until
    found = readable_rows(work.raw, item, work.say, last)
    if found is None and work.raw.text(item.key) is None:
        work.say(
            f"missing {item.key}: its file is not in _raw; no candle of it is written"
        )
    return found or []


def rows_read(work: Work, items: list[Kept], until: int) -> list[tuple[Kept, list]]:
    read: dict[str, list] = {}

    def rows_of(item: Kept) -> list:
        if item.key not in read:
            read[item.key] = answer_rows(work, item, until)
        return read[item.key]

    chosen = preferred(items, lambda k: any(r[1] & ANY_GREEK for r in rows_of(k)))
    return [(item, rows_of(item)) for item in chosen]


def read_answers(work: Work, task: Task, rows: DayRows) -> tuple[dict[str, Seen], int]:
    by_symbol: dict[str, list[Kept]] = {}
    for item in inside(task.answers, task.first, task.last):
        by_symbol.setdefault(item.symbol, []).append(item)
    seen: dict[str, Seen] = {}
    answers = 0
    for symbol, items in by_symbol.items():
        for item, found in rows_read(work, items, day_end(task.last)):
            if not found:
                continue
            answers += 1
            rows.add(symbol, found, task.first, task.last)
            earliest = min(row[0] for row in found)
            prior = seen.get(symbol)
            first = earliest if prior is None else min(prior.first, earliest)
            seen[symbol] = Seen(item, first)
    return seen, answers


def day_chain(
    work: Work, task: Task, book: Book, held: Day
) -> tuple[ChainHeader, tuple[ChainFrame, ...]] | str:
    spot = held.table.get(work.group.underlying)
    if not any(symbol in held.table for symbol in task.contracts):
        opened = day_start(held.day)
        begun = book.earlier or any(s.first < opened for s in held.seen.values())
        return QUIET if spot and begun else ""
    if not spot:
        return NO_SPOT
    listed = listed_by(book, held, task.expiry, min(spot))
    if not listed:
        return UNLISTED
    header, frames = chain_at(work.group, work.step, held, task.expiry, listed)
    if not any(any(f.calls.flags) or any(f.puts.flags) for f in frames):
        return QUIET
    return header, frames


def write_expiry(work: Work, task: Task, market: DayRows) -> Written:
    rows = DayRows(work.spill_folder(f"{task.expiry}_{task.first}"), work.hold_bytes)
    seen, answers = read_answers(work, task, rows)
    earlier = frozenset(
        k.symbol
        for k in task.answers
        if k.end < day_start(task.first) and work.raw.candles(k.key) > 0
    )
    book = Book({task.expiry: task.contracts}, {}, earlier)
    written, missed = [], {}
    for day in sorted(market.days() | rows.days()):
        if not task.first <= day <= task.last:
            continue
        held = Day(day, {**market.table(day), **rows.table(day)}, seen)
        chain = day_chain(work, task, book, held)
        if isinstance(chain, tuple):
            data = encode_chain(*chain, work.files.codec)
            is_ours = work.files.write(work.path(day, task.expiry), data)
            chain = "" if is_ours else OF_OTHERS
            if is_ours:
                written.append(day)
        if chain:
            missed.setdefault(chain, []).append(day)
    rows.close()
    return Written(written, missed, answers)


def market_rows(work: Work, spots: list[Kept], tasks: list[Task]) -> DayRows:
    first, last = min(t.first for t in tasks), max(t.last for t in tasks)
    market = DayRows(work.spill_folder(f"market_{first}"), work.hold_bytes)
    for item in inside(spots, first, last):
        found = readable_rows(work.raw, item, work.say) or []
        market.add(item.symbol, found, first, last)
    return market


def days_text(days: list[date]) -> str:
    if not days:
        return ""
    if len(days) == 1:
        return f" (1 day, {days[0]})"
    return f" ({len(days)} days, {days[0]} to {days[-1]})"


def say_missed(work: Work, missed: Missed) -> None:
    for reason, gone in missed.items():
        names = ", ".join(f"{e}{days_text(days)}" for e, days in sorted(gone.items()))
        work.say(f"{work.named}: not written, {reason}: {names}")


@dataclass(frozen=True)
class Stray:
    expiry: date
    why: str
    files: dict[date, Path]


def strays_of(work: Work, found: Expiries, span: tuple[date, date]) -> Iterator[Stray]:
    since = {
        expiry: before
        for before, expiry in pairwise(found.known)
        if expiry in map(found.nearest, found.gone)
    }
    beside = {
        expiry: f"it is the nearest expiry after {before}, which is CHAIN's"
        for expiry, before in since.items()
    }
    for expiry, why in sorted((found.gone | beside).items()):
        first = since[expiry] + ONE_DAY if expiry in since else span[0]
        asked = days(max(first, span[0]), min(expiry, span[1]))
        files = {day: work.path(day, expiry) for day in asked}
        there = {day: path for day, path in files.items() if path.is_file()}
        if there:
            yield Stray(expiry, why, there)


def remove_strays(
    work: Work, found: Expiries, span: tuple[date, date], dry_run: bool = False
) -> int:
    removed, verb = 0, "would remove" if dry_run else "removed"
    for stray in strays_of(work, found, span):
        remove = work.files.is_own if dry_run else work.files.remove
        gone = [day for day, path in stray.files.items() if remove(path)]
        removed += len(gone)
        if gone:
            work.say(
                f"{work.named}: {verb} {stray.expiry}{days_text(gone)}: {stray.why}"
            )
    return removed


def write_expiries(
    raw: Raw,
    out: Path,
    group: Group,
    index: list[Kept],
    step: Step,
    window: tuple[date, date],
    codec: Codec,
    say: Callable[[str], None],
    hold_bytes: int = HOLD_BYTES,
    files: OwnFiles | None = None,
    dry_run: bool = False,
) -> Outcome:
    work = Work(raw, out, group, step, files or OwnFiles(codec), say, hold_bytes)
    read, missed = read_kept(raw, group, index, window, say), {}
    if dry_run:
        return Outcome(0, 0, remove_strays(work, read.expiries, window, dry_run))
    tasks = tasks_of(work, read, window, missed)
    ready = {task.expiry: up_to_date(work, task) for task in tasks}
    due = [task for task in tasks if ready[task.expiry] is None]
    spots = [k for k in read.mine if k.expiry is None]
    market = market_rows(work, spots, due) if due else None
    fresh: list[Written] = []
    for task in tasks:
        done = ready[task.expiry]
        if done is None:
            done = write_expiry(work, task, market)
            keep_record(work, task, done)
            fresh.append(done)
        for reason, gone in done.missed.items():
            missed.setdefault(reason, {})[task.expiry] = gone
    if market is not None:
        market.close()
    say_missed(work, missed)
    kept = [done for done in ready.values() if done is not None]
    written, held = (sum(len(d.days) for d in some) for some in (fresh, kept))
    say(
        f"{work.named}: {written} day files written for"
        f" {sum(1 for d in fresh if d.days)} expiries from"
        f" {sum(d.answers for d in fresh)} answers;"
        f" {held} files of {sum(1 for d in kept if d.days)} expiries were up to date"
    )
    return Outcome(written, held, remove_strays(work, read.expiries, window))
