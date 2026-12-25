from datetime import date

from tools.fyers.answers import contract_lists
from tools.fyers.backfill import Backfill
from tools.fyers.commands import RUN_DATE, Usage, World, done_line, pace, started
from tools.fyers.fetching import Summary
from tools.fyers.left_fno import FINEST, begun
from tools.fyers.listed import (
    Lists,
    Short,
    again_key,
    count,
    kept_contracts,
    kinds,
    short_lists,
    sizes,
    still_short,
)
from tools.fyers.names import underlying_name
from tools.fyers.rawstore import Raw
from tools.fyers.report import plural
from tools.fyers.sources import pinned


def add_lists_again(commands):
    command = commands.add_parser(
        "lists-again",
        help="ask once more for a stock's contract list that names no future and few "
        "contracts beside its neighbours, then for the contracts it adds",
    )
    command.add_argument(
        "--expiry",
        type=date.fromisoformat,
        action="append",
        help="the lists of this expiry alone, or more than once",
    )
    command.add_argument(
        "--underlying",
        action="append",
        help="one stock alone, or more than once: HDFCBANK, NSE:TCS-EQ, ...",
    )
    command.add_argument(
        "--dry-run", action="store_true", help="count the requests, calling nothing"
    )
    command.add_argument("--out", help="FYERS_OUT: where _raw and _state live")
    return command


def chosen(raw: Raw, options) -> list[Short]:
    held = sizes(raw)
    names = set(options.underlying or ())
    if names:
        held = {
            symbol: by_expiry
            for symbol, by_expiry in held.items()
            if names & {symbol, underlying_name({}, symbol)}
        }
    known = {n for symbol in held for n in (symbol, underlying_name({}, symbol))}
    expiries = set(options.expiry or ())
    lacking = sorted(names - known) + sorted(
        f"{day}" for day in expiries.difference(*held.values())
    )
    if lacking:
        raise Usage(f"no contract list is kept for {', '.join(lacking)}")
    found = short_lists(raw, held)
    return [short for short in found if not expiries or short.expiry in expiries]


def held_text(lists: Lists) -> str:
    future = "a future among them" if lists[1] else "no future"
    return f"{plural(count(lists), 'contract')}, {future}"


def usual_text(short: Short) -> str:
    return f"where {short.usual} contracts are usual"


def answered_line(raw: Raw, short: Short) -> str:
    place = f"{short.underlying} {short.expiry}"
    if again_key(short.underlying, short.expiry) not in raw.done:
        return f"{place}: FYERS did not answer; the next run asks again"
    lists = kept_contracts(raw, short.underlying, short.expiry)
    if still_short(short, lists):
        return f"{place}: still short: {held_text(lists)}, {usual_text(short)}"
    return f"{place}: now {held_text(lists)}, in place of {short.held}"


def jobs_of(raw: Raw, shorts: list[Short]) -> list[tuple]:
    found = [
        Backfill.expired_job(symbol, kind, short.underlying, short.expiry, FINEST)
        for short in shorts
        for symbol, kind in kinds(kept_contracts(raw, short.underlying, short.expiry))
    ]
    return sorted(found, key=lambda job: job[1] == "option")


def heading(shorts: list[Short], unasked: list[Short]) -> str:
    return (
        f"Short contract lists: {len(shorts)}, "
        f"{len(unasked)} of them not asked again yet"
    )


def not_asked(raw: Raw, shorts: list[Short]) -> list[Short]:
    return [s for s in shorts if again_key(s.underlying, s.expiry) not in raw.done]


def top_up_lines(shorts: list[Short], run_day: date) -> list[str]:
    since = sum(short.expiry >= run_day for short in shorts)
    if not since:
        return []
    return [f"Expiring since the run date, their contracts left to topup: {since}"]


def dry_lines(
    raw: Raw, shorts: list[Short], run_day: date, per_minute: int
) -> list[str]:
    unasked = not_asked(raw, shorts)
    ours = [short for short in shorts if short.expiry < run_day]
    guess = sum(s.usual - s.held for s in ours if s in unasked)
    asked = [short for short in ours if short not in unasked]
    left = len({job for job in jobs_of(raw, asked) if not begun(raw, job)})
    total = len(unasked) + guess + left
    minutes = round(total / per_minute)
    return [
        *(
            f"{s.underlying} {s.expiry}: "
            f"{held_text(kept_contracts(raw, s.underlying, s.expiry))}, {usual_text(s)}"
            for s in shorts
        ),
        heading(shorts, unasked),
        *top_up_lines(shorts, run_day),
        (
            f"Left to ask: {len(unasked)} lists, about {guess} contracts, estimated "
            f"from the lists beside them, and {left} contracts of the lists asked again"
        ),
        (
            f"About {total} requests, {minutes} minutes at {per_minute} a minute. "
            "Nothing was called."
        ),
    ]


class ListsAgain(Backfill):
    def ask_list(self, underlying: str, expiry: date) -> None:
        self.ask(
            again_key(underlying, expiry),
            lambda: self.client.contracts(underlying, expiry),
            lambda answer: sum(map(len, contract_lists(answer))),
        )

    def run_again(self, shorts: list[Short], run_day: date) -> Summary:
        self.today = run_day
        self.failed_before = frozenset(
            e["key"] for e in self.errors.entries() if "key" in e
        )
        self.say(heading(shorts, not_asked(self.raw, shorts)))
        self.together(self.ask_list, [(s.underlying, s.expiry) for s in shorts])
        for short in shorts:
            self.say(answered_line(self.raw, short))
        for line in top_up_lines(shorts, run_day):
            self.say(line)
        jobs = jobs_of(self.raw, [s for s in shorts if s.expiry < run_day])
        self.say(f"The contracts of these lists: {len(jobs)}, futures first")
        self.each(jobs)
        return self.summary


def do_lists_again(options, world: World) -> int:
    if not options.dry_run:
        backfill, day = started(options, world, ListsAgain)
        backfill.run_again(chosen(backfill.raw, options), day)
        backfill.say(done_line(backfill))
        return 0
    per_minute = pace(options)
    out = world.path(options.out, "FYERS_OUT", "out")
    day = pinned(out / "_state" / RUN_DATE)
    if day is None:
        raise Usage("nothing to ask again: run python -m tools.fyers download first")
    raw = Raw(out, world.codec())
    for line in dry_lines(raw, chosen(raw, options), day, per_minute):
        world.write(line)
    return 0
