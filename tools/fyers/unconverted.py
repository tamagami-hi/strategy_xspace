import json
from array import array
from collections.abc import Callable, Iterable
from dataclasses import dataclass, field
from datetime import date, timedelta
from pathlib import Path

from tools.fyers.answers import candle_times
from tools.fyers.chain import listed_expiries
from tools.fyers.expiryday import Series, counted_text
from tools.fyers.fno import COMMODITIES, FNO, MINUTE
from tools.fyers.fnorecords import Answer
from tools.fyers.groups import CHAIN, EQUITY, FUTURES
from tools.fyers.ist import ist_day, session_minutes
from tools.fyers.kept import Kept, is_future, is_live_future, kept_of
from tools.fyers.ladder import STEPS, Step
from tools.fyers.later import LEFT_FOUND, LEFT_STAGE, without_series
from tools.fyers.masters import Master
from tools.fyers.names import folder_name, index_names, roots, underlying_name
from tools.fyers.rawstore import Codec, Raw
from tools.fyers.rolls import own_since
from tools.fyers.universe import exchange_of, stages
from tools.fyers.written import FnoRecords, Tree, served_from

INDEX = "INDEX"
SHOWN = 3
ONE_DAY = timedelta(days=1)
STEP_OF = {step.name: step for step in STEPS}
LEFT = " of stocks that left F&O"
RUN = "python3 -m tools.fyers"
EARLY = "expired contracts asked before FYERS had the expiry day"


@dataclass(frozen=True)
class Kind:
    title: str
    command: str = ""
    dated: bool = True


@dataclass
class Missing:
    candles: int = 0
    first: date = date.max
    last: date = date.min
    places: array = field(default_factory=lambda: array("q"))

    def add(self, answer: Answer) -> None:
        self.candles += answer.candles
        contract = answer.item.expiry is not None
        begins = served_from(answer.item) if contract else ist_day(answer.item.start)
        self.first = min(self.first, begins)
        self.last = max(self.last, ist_day(answer.item.end))
        self.places.append(answer.place)


@dataclass(frozen=True)
class Names:
    indices: dict[str, str]
    underlyings: dict[str, str]
    begun: frozenset[str]
    left: frozenset[str]

    def folder(self, underlying: str) -> str:
        return folder_name(underlying_name(self.underlyings, underlying))

    def spot(self, symbol: str) -> str:
        exchange = exchange_of(symbol)
        if not symbol.endswith("-INDEX"):
            return f"{EQUITY}/{exchange}"
        name = self.indices.get(symbol) or symbol.split(":", 1)[1]
        return f"{INDEX}/{exchange}/{folder_name(name)}"


def names_from(run: dict[str, Master], newest: dict[str, Master], out: Path) -> Names:
    found = out / "_state" / LEFT_FOUND
    lines = found.read_text().splitlines() if found.is_file() else []
    return Names(
        index_names(newest) | index_names(run),
        roots(newest) | roots(run),
        frozenset(symbol for stage in stages(run) for symbol in stage.spots),
        frozenset(line.split()[0] for line in lines if line),
    )


@dataclass
class Futures:
    expiries: set[date] = field(default_factory=set)
    live: list[Kept] = field(default_factory=list)
    unfiled: list[Answer] = field(default_factory=list)


class Search:
    def __init__(self, raw: Raw, folders: list[Path], names: Names, codec: Codec):
        self.raw, self.names = raw, names
        self.tree, self.records = Tree(folders, codec), FnoRecords(folders)
        self.missing: dict[Kind, Missing] = {}
        self.options: dict[str, dict[date, dict[tuple[date, date], array]]] = {}
        self.futures: dict[str, Futures] = {}
        self.spots: set[str] = set()
        self.by_rule = 0

    def miss(self, kind: Kind, answer: Answer) -> None:
        self.missing.setdefault(kind, Missing()).add(answer)

    def found(self, answer: Answer, step: Step, place: str) -> bool:
        first, last = ist_day(answer.item.start), ist_day(answer.item.end)
        return bool(self.tree.between(step, place, first, last))

    def left_out(self, answer: Answer, step: Step) -> bool:
        if step == MINUTE:
            return False
        if is_live_future(answer.item):
            return True
        if step.unit != "minute" or answer.candles > 1:
            return False
        times = candle_times(json.loads(self.raw.data(answer.file) or "{}"))
        length = int(step.resolution) * 60
        return all(stamp > answer.item.end + 1 - length for stamp in times)

    def look(self) -> None:
        done = self.raw.done
        for _, entry in done.placed():
            step = STEP_OF.get(entry["key"].split("/", 1)[0])
            item = None if step is None else kept_of(entry, step)
            if item is None or entry.get("candles", 0) == 0:
                continue
            at = done.place_of(item.key)
            answer = Answer(item, at, entry["file"], entry["candles"])
            if self.left_out(answer, step):
                self.by_rule += 1
            elif item.expiry is None:
                self.look_for_spot(answer, step)
            elif step == MINUTE:
                self.look_for_contract(answer)
            else:
                self.look_for_coarse(answer, step)
        self.look_for_futures()
        self.look_for_chains()

    def look_for_spot(self, answer: Answer, step: Step) -> None:
        symbol = answer.item.symbol
        if step == MINUTE:
            self.spots.add(without_series(symbol))
        place = self.names.spot(symbol)
        first, last = ist_day(answer.item.start), ist_day(answer.item.end)
        files = self.tree.between(step, place, first, last)
        if symbol not in self.names.begun and place.startswith(EQUITY):
            files = [f for f in files if self.tree.lists(f, symbol)][:1]
        if files:
            return
        index = place.startswith(INDEX)
        what = f"indices in no {INDEX} file" if index else f"cash in no {EQUITY} file"
        stage = "--stage 1 --stage 2" if index else "--stage 3"
        kind = {
            "1MIN": Kind(f"1MIN {what}", f"frames {stage}"),
            "1DAY": Kind(f"1DAY {what}", "days", False),
            "1MONTH": Kind(f"1MONTH {what}", "months", False),
        }.get(step.name)
        coarse = Kind(
            f"{step.name} {what}", "" if index else f"frames {stage} --step {step.name}"
        )
        self.miss(kind or coarse, answer)

    def look_for_contract(self, answer: Answer) -> None:
        item = answer.item
        exchange = exchange_of(item.underlying)
        folder = self.names.folder(item.underlying)
        if self.records.unread(exchange, folder, answer):
            self.miss(Kind("answers the writer could not read"), answer)
        elif not self.records.holds(exchange, folder, answer):
            title = f"1MIN contracts of {exchange} in no {FNO} file"
            self.miss(Kind(title, f"fno --exchange {exchange}"), answer)
        if exchange == COMMODITIES:
            return
        if not is_future(item):
            window = (ist_day(item.start), ist_day(item.end))
            by_expiry = self.options.setdefault(item.underlying, {})
            by_window = by_expiry.setdefault(item.expiry, {})
            by_window.setdefault(window, array("q")).append(answer.place)
            return
        held = self.futures.setdefault(item.underlying, Futures())
        held.expiries.add(item.expiry)
        if is_live_future(item):
            held.live.append(item)
        if not self.found(answer, MINUTE, f"{FUTURES}/{exchange}/{folder}"):
            held.unfiled.append(answer)

    def framed(self, what: str, segment: str, underlying: str) -> Kind:
        left = underlying in self.names.left
        stage = f"--stage {LEFT_STAGE}" if left else "--stage 1 --stage 2 --stage 4"
        title = f"1MIN {what}{LEFT if left else ''} in no {segment} file"
        return Kind(title, f"frames {stage}")

    def look_for_coarse(self, answer: Answer, step: Step) -> None:
        item = answer.item
        what, segment = ("futures", FUTURES) if is_future(item) else ("options", FNO)
        place = f"{exchange_of(item.underlying)}/{self.names.folder(item.underlying)}"
        if not self.found(answer, step, f"{segment}/{place}"):
            self.miss(Kind(f"{step.name} {what} in no {segment} file"), answer)

    def look_for_futures(self) -> None:
        for underlying, held in sorted(self.futures.items()):
            if not held.unfiled:
                continue
            _, listed = listed_expiries(self.raw, underlying, lambda line: None)
            since = own_since(held.live, held.expiries | listed)
            kind = self.framed("futures", FUTURES, underlying)
            for answer in held.unfiled:
                own = since.get(answer.item.key, date.min)
                if own > ist_day(answer.item.end):
                    self.by_rule += 1
                else:
                    self.miss(kind, answer)

    def look_for_chains(self) -> None:
        for underlying, by_expiry in sorted(self.options.items()):
            if without_series(underlying) not in self.spots:
                continue
            opened = date.min
            for expiry in sorted(by_expiry):
                unfiled = self.unfiled(underlying, by_expiry[expiry], opened)
                if any(self.could_be_a_chain(a, days) for a, days in unfiled):
                    kind = self.framed("options", CHAIN, underlying)
                    for answer, _ in unfiled:
                        self.miss(kind, answer)
                else:
                    self.by_rule += len(unfiled)
                opened = expiry + ONE_DAY

    def unfiled(
        self, underlying: str, by_window: dict, opened: date
    ) -> list[tuple[Answer, list[str]]]:
        place = f"{exchange_of(underlying)}/{self.names.folder(underlying)}"
        spot, found = self.names.spot(underlying), []
        for (start, last), places in by_window.items():
            first = max(opened, start)
            if first > last or self.tree.between(
                MINUTE, f"{CHAIN}/{place}", first, last
            ):
                continue
            days = self.tree.between(MINUTE, spot, first, last)
            if days:
                found += [(self.at(place), days) for place in places]
        return found

    def at(self, place: int) -> Answer:
        entry = self.raw.done.line_at(place)
        item = kept_of(entry, MINUTE)
        return Answer(item, place, entry["file"], entry["candles"])

    def could_be_a_chain(self, answer: Answer, spot_days: list[str]) -> bool:
        times = candle_times(json.loads(self.raw.data(answer.file) or "{}"))
        if not times:
            return False
        begun, last = ist_day(min(times)), spot_days[-1].rsplit("/", 1)[-1]
        traded_by_the_open = min(times) <= session_minutes(begun)[0]
        return f"{begun}" < last or (f"{begun}" == last and traded_by_the_open)


def counted(count: int, what: str) -> str:
    return f"{count} {what}{'' if count == 1 else 's'}"


def report(search: Search, say: Callable[[str], None]) -> bool:
    places: set[int] = set()
    line_at = search.raw.done.line_at
    for kind, held in sorted(search.missing.items(), key=lambda pair: pair[0].title):
        places.update(held.places)
        say(
            f"{kind.title}: {counted(len(held.places), 'answer')}, "
            f"{counted(held.candles, 'candle')}, {held.first} to {held.last}"
        )
        if kind.command:
            dates = f" --from {held.first} --to {held.last}" if kind.dated else ""
            say(f"  {RUN} {kind.command}{dates}")
        for place in held.places[:SHOWN]:
            say(f"  {line_at(place)['key']}")
    older = search.records.older()
    for day, why in older.items():
        say(f"1MIN {FNO} {day} keeps its older file: {why}")
    if places:
        still = "needs" if len(places) == 1 else "need"
        say(f"{counted(len(places), 'raw answer')} still {still} a day file")
    elif not older:
        rule = counted(search.by_rule, "answer")
        say(
            f"every raw answer that holds a candle is in a day file ({rule} left out "
            "by rule)"
        )
    return bool(places or older)


def report_early(early: Iterable[Series], say: Callable[[str], None]) -> bool:
    found = list(early)
    if found:
        days = f"{found[0][1]} to {found[-1][1]}"
        say(f"{counted_text(len(found))}, {days}: topup asks that day again")
        for underlying, expiry, symbol in found[:SHOWN]:
            say(f"  {underlying}/{expiry}/{symbol}")
    return bool(found)


def save_list(search: Search, early: Iterable[Series], path: Path) -> None:
    with path.open("w") as listed:
        for kind, held in sorted(search.missing.items(), key=lambda p: p[0].title):
            for place in held.places:
                key = search.raw.done.line_at(place)["key"]
                listed.write(f"{kind.title}\t{key}\n")
        for underlying, expiry, symbol in early:
            listed.write(f"{EARLY}\t{underlying}/{expiry}/{symbol}\n")
