import json
from collections import Counter
from collections.abc import Iterator
from dataclasses import dataclass
from datetime import date, timedelta
from itertools import batched
from pathlib import Path

from tools.fyers.answers import expiry_lists
from tools.fyers.backfill import LIST_DAYS, Backfill, expiries_key
from tools.fyers.fetching import Summary, key_of
from tools.fyers.files import append_line, lines_of, write_text
from tools.fyers.ist import day_start, windows
from tools.fyers.ladder import (
    INVALID_INPUT,
    SAFETY_FLOOR,
    STEPS,
    Refused,
    cutoff,
    window_start,
)
from tools.fyers.later import LEFT_FOUND, LEFT_STAGE
from tools.fyers.listed import Lists, contracts_key, kept_contracts, kinds
from tools.fyers.masters import EQUITY, Master
from tools.fyers.rawstore import Raw
from tools.fyers.topup import Span, without_expiry_in
from tools.fyers.universe import EXPIRED_FROM, fno_underlyings, of_kind

LEFT_STAGES = (LEFT_STAGE,)
LISTED_FROM = EXPIRED_FROM["NSE"]
ASKED = "left-fno-asked.jsonl"
ASKED_STANDS = timedelta(days=28)
DHAN_OPTIONS_FROM = date(2022, 1, 1)
JOBS_AT_ONCE = 5_000
NO_SUCH_SYMBOL = [Refused(INVALID_INPUT)] * 2
ONE_DAY = timedelta(days=1)
FINEST = STEPS[:1]


@dataclass(frozen=True)
class Searched:
    name: str
    expiries: tuple[date, ...] = ()
    refused: bool = False


def out_of_fno(begun: dict[str, Master], masters: dict[str, Master]) -> list[str]:
    then, now = (set(fno_underlyings(m, stock=True)) for m in (begun, masters))
    return [s for s in of_kind(masters, EQUITY, "NSE_CM") if s not in then & now]


def heading(names: list[str], span: Span) -> str:
    return (
        f"Stage {LEFT_STAGE}, stocks that left F&O: {len(names)} NSE stocks out of "
        f"F&O on {span.first} or {span.today}"
    )


def asked_days(state: Path, yesterday: date) -> dict[str, date]:
    found = {
        entry["symbol"]: date.fromisoformat(entry["to"])
        for entry in lines_of(state / ASKED)
    }
    return {n: day for n, day in found.items() if day >= yesterday - ASKED_STANDS}


def list_windows(
    name: str, asked: dict[str, date], yesterday: date
) -> list[tuple[date, date]]:
    return windows(LISTED_FROM, asked.get(name, yesterday), LIST_DAYS)


def begun(raw: Raw, job: tuple) -> bool:
    symbol, _, endpoint, boundary, (step,), place = job
    end = cutoff(step, boundary)
    start = window_start(step, end, SAFETY_FLOOR)
    return key_of(step.name, endpoint, place, symbol, f"{start}-{end}") in raw.done


def contracts_left(raw: Raw, name: str, day: date, lists: Lists) -> Counter[str]:
    return Counter(
        kind
        for symbol, kind in set(kinds(lists))
        if not begun(raw, Backfill.expired_job(symbol, kind, name, day, FINEST))
    )


def left_lines(raw: Raw, state: Path, names: list[str], span: Span) -> list[str]:
    yesterday = span.today - ONE_DAY
    asked = asked_days(state, yesterday)
    lists = contracts = stocks = 0
    left: Counter[str] = Counter()
    for name in names:
        texts = [
            raw.text(expiries_key(name, *window))
            for window in list_windows(name, asked, yesterday)
        ]
        held = [expiry_lists(json.loads(text)) for text in texts if text is not None]
        days = {day for answer in held for dates in answer for day in dates}
        lists += len(texts) - len(held)
        stocks += bool(days)
        for day in (day for day in days if day <= span.last):
            named = kept_contracts(raw, name, day)
            if named is None:
                contracts += 1
            else:
                left += contracts_left(raw, name, day, named)
    return [
        f"{heading(names, span)}, at most {lists} expiry lists left",
        (
            f"{stocks} stocks found so far: {contracts} contract lists, "
            f"{left['future']} futures and {left['option']} options left, "
            f"{contracts + left.total()} requests or more; a list not held yet may "
            "name more"
        ),
    ]


class LeftWalk(Backfill):
    asked_before: dict[str, date]
    run_day: date

    def reference_boundary(self) -> int:
        return day_start(self.run_day)

    def searched(self, name: str) -> Searched:
        if not self.readable(name):
            return Searched(name)
        yesterday = self.today - ONE_DAY
        spans = list_windows(name, self.asked_before, yesterday)
        answers: list[frozenset[date] | Refused] = []
        for first, last in (spans[-1], *spans[:-1]):
            answers.append(self.expiry_list(name, first, last))
            if answers == NO_SUCH_SYMBOL:
                return Searched(name, refused=True)
        if name not in self.asked_before:
            entry = {"symbol": name, "to": yesterday.isoformat()}
            with self.lock:
                append_line(self.state / ASKED, entry, sync=False)
        listed = (answer for answer in answers if not isinstance(answer, Refused))
        return Searched(name, tuple(sorted(frozenset().union(*listed))))

    def search(self, names: list[str]) -> list[Searched]:
        answers = self.together(self.searched, [(name,) for name in names])
        found = [answer for answer in answers if answer.expiries]
        write_text(
            self.state / LEFT_FOUND,
            "".join(f"{s.name} {s.expiries[0]} {s.expiries[-1]}\n" for s in found),
        )
        refused = sum(answer.refused for answer in answers)
        self.say(
            f"{len(found)} of {len(names)} stocks had F&O since then, {refused} refused; "
            f"the list is in _state/{LEFT_FOUND}"
        )
        return found

    def futures_of(self, name: str, day: date) -> list[tuple]:
        return [
            self.expired_job(symbol, kind, name, day, FINEST)
            for symbol, kind in self.contract_list(name, day)
            if kind == "future"
        ]

    def options_of(self, pairs: list[tuple[str, date]]) -> Iterator[tuple]:
        return (
            self.expired_job(symbol, kind, name, day, FINEST)
            for name, day in pairs
            for symbol, kind in self.contract_list(name, day)
            if kind == "option"
        )

    def run_left(self, names: list[str], span: Span) -> Summary:
        self.today, self.run_day = span.today, span.first
        self.asked_before = asked_days(self.state, span.today - ONE_DAY)
        self.failed_before = frozenset(
            e["key"] for e in self.errors.entries() if "key" in e
        )
        self.say(f"{heading(names, span)}, asked for expiries since {LISTED_FROM}")
        self.ask_expiry_days(without_expiry_in(self.raw, span, set(names).__contains__))
        found = self.search(names)
        pairs = sorted(
            ((s.name, day) for s in found for day in s.expiries if day <= span.last),
            key=lambda pair: (pair[1], pair[0]),
        )
        self.say(f"Stage {LEFT_STAGE}: the futures of {len(pairs)} expiries")
        self.each([j for jobs in self.together(self.futures_of, pairs) for j in jobs])
        held = [pair for pair in pairs if contracts_key(*pair) in self.raw.done]
        early = [pair for pair in held if pair[1] < DHAN_OPTIONS_FROM]
        for part, which in (
            (early, f"before {DHAN_OPTIONS_FROM}"),
            (held[len(early) :], f"since {DHAN_OPTIONS_FROM}"),
        ):
            self.say(f"Stage {LEFT_STAGE}: the options of {len(part)} expiries {which}")
            for jobs in batched(self.options_of(part), JOBS_AT_ONCE):
                self.each(list(jobs))
        return self.summary
