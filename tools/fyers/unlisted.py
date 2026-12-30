from collections import Counter
from dataclasses import dataclass
from datetime import date
from decimal import Decimal

from tools.fyers.backfill import Backfill
from tools.fyers.commands import (
    Usage,
    World,
    done_line,
    masters_for,
    pace,
    started,
)
from tools.fyers.fetching import key_of
from tools.fyers.greeks import GREEKS
from tools.fyers.ladder import SAFETY_FLOOR, Cover, cutoff, window_start
from tools.fyers.left_fno import FINEST, begun
from tools.fyers.listed import (
    CONTRACTS,
    kept_contracts,
    under_its_share,
    usual_size,
)
from tools.fyers.masters import Master
from tools.fyers.names import monthly_code, option_parts, roots, weekly_code
from tools.fyers.rawstore import Raw
from tools.fyers.report import plural
from tools.fyers.universe import exchange_of

SIDES = ("CE", "PE")


@dataclass(frozen=True)
class Asked:
    underlying: str
    root: str
    expiry: date
    lists: tuple[date, ...]
    listed: frozenset[str]
    beside: tuple[date, ...]
    names: tuple[str, ...]

    def jobs(self, raw: Raw) -> list[tuple]:
        jobs = [
            Backfill.expired_job(name, "option", self.underlying, self.expiry, FINEST)
            for name in self.names
        ]
        return [job for job in jobs if not begun(raw, job)]


def add_unlisted(commands):
    command = commands.add_parser(
        "unlisted",
        help="ask the expired route for options of one expiry that FYERS' list lacks, "
        "by their names: those given, or one for each strike of the expiries beside it",
    )
    command.add_argument("--underlying", required=True, help="NIFTY, SENSEX, SBIN, ...")
    command.add_argument("--expiry", type=date.fromisoformat, required=True)
    command.add_argument(
        "--name", action="append", help="this option alone, or more than once"
    )
    command.add_argument(
        "--dry-run", action="store_true", help="count the requests, calling nothing"
    )
    command.add_argument("--out", help="FYERS_OUT: where _raw and _state live")
    return command


def owner_of(masters: dict[str, Master], asked: str) -> tuple[str, str]:
    for underlying, root in roots(masters).items():
        if asked in (underlying, root):
            return underlying, root
    raise Usage(f"no F&O underlying is named {asked}")


def list_sizes(raw: Raw, underlying: str) -> dict[date, int]:
    start = f"lists/{CONTRACTS}/{underlying}/"
    return {
        date.fromisoformat(entry["key"].removeprefix(start)): entry["candles"]
        for entry in raw.entries()
        if entry["key"].startswith(start)
    }


def expiries_beside(sizes: dict[date, int], expiry: date) -> tuple[date, ...]:
    held = {expiry: 0, **sizes}
    usual = usual_size(held, expiry)
    full = [d for d in sorted(sizes) if not under_its_share(sizes[d], usual)]
    before = [day for day in full if day < expiry][-1:]
    return (*before, *[day for day in full if day > expiry][:1])


def options_listed(raw: Raw, underlying: str, expiry: date) -> list[str]:
    return (kept_contracts(raw, underlying, expiry) or ([], []))[0]


def code_of(listed: list[str], root: str, expiry: date) -> str:
    codes = {
        code
        for code in (weekly_code(expiry), monthly_code(expiry))
        for name in listed
        if name.split(":")[-1].startswith(f"{root}{code}")
        and option_parts(name, root, expiry) is not None
    }
    if len(codes) != 1:
        raise Usage(
            f"FYERS' list of {expiry} names no contract to build the others after: "
            "give them with --name"
        )
    return codes.pop()


def strikes_of(raw: Raw, underlying: str, root: str, days: tuple) -> list[Decimal]:
    parts = (
        option_parts(name, root, day)
        for day in days
        for name in options_listed(raw, underlying, day)
    )
    return sorted({strike for strike, _ in filter(None, parts)})


def names_given(names: list[str], root: str, expiry: date) -> tuple[str, ...]:
    for name in names:
        if option_parts(name, root, expiry) is None:
            raise Usage(f"{name} is no option of {root} that expires on {expiry}")
    return tuple(dict.fromkeys(names))


def asked_of(raw: Raw, masters: dict[str, Master], options, today: date) -> Asked:
    underlying, root = owner_of(masters, options.underlying)
    expiry = options.expiry
    if expiry >= today:
        raise Usage(f"{expiry} is not over: the expired route has no contract of it")
    sizes = list_sizes(raw, underlying)
    listed = options_listed(raw, underlying, expiry)
    if options.name:
        names, beside = names_given(options.name, root, expiry), ()
    else:
        beside = expiries_beside(sizes, expiry)
        code = code_of(listed, root, expiry)
        names = tuple(
            f"{exchange_of(underlying)}:{root}{code}{strike}{side}"
            for strike in strikes_of(raw, underlying, root, beside)
            for side in SIDES
        )
        if not names:
            raise Usage("no list of an expiry beside it is kept: give them with --name")
    lists = tuple(sorted(sizes))
    return Asked(underlying, root, expiry, lists, frozenset(listed), beside, names)


def window_key(job: tuple, endpoint: str) -> str:
    symbol, _, _, boundary, (step,), place = job
    end = cutoff(step, boundary)
    start = window_start(step, end, SAFETY_FLOOR)
    return key_of(step.name, endpoint, place, symbol, f"{start}-{end}")


def holds(raw: Raw, asked: Asked) -> set[str]:
    found = set()
    for name in asked.names:
        job = Backfill.expired_job(
            name, "option", asked.underlying, asked.expiry, FINEST
        )
        keys = [window_key(job, endpoint) for endpoint in (GREEKS, "expired")]
        if any(raw.candles(key) > 0 for key in keys):
            found.add(name)
    return found


def filed_elsewhere(raw: Raw, asked: Asked) -> Counter[date]:
    found: Counter[date] = Counter()
    for day in asked.lists:
        if day != asked.expiry:
            names = options_listed(raw, asked.underlying, day)
            found[day] = sum(
                option_parts(name, asked.root, asked.expiry) is not None
                for name in names
            )
    return +found


def heading(raw: Raw, asked: Asked, jobs: list[tuple]) -> list[str]:
    place = f"{asked.underlying} {asked.expiry}"
    lines = [f"{place}: FYERS' list names {plural(len(asked.listed), 'option')}"]
    if asked.beside:
        days = " and ".join(f"{day}" for day in asked.beside)
        lines[0] += f"; the strikes are those of {days}"
    for day, count in sorted(filed_elsewhere(raw, asked).items()):
        lines.append(f"{place}: {plural(count, 'option')} of it are listed under {day}")
    lines.append(f"{len(asked.names)} names, {len(jobs)} of them not asked yet")
    return lines


def in_order(raw: Raw, asked: Asked) -> list[tuple]:
    jobs = asked.jobs(raw)
    unlisted = [job for job in jobs if job[0] not in asked.listed]
    first = unlisted[len(unlisted) // 2 :][:1]
    return first + [job for job in jobs if job not in first]


def traded(covers: list[Cover] | None) -> bool:
    return any(cover.first is not None for cover in covers or ())


class Unlisted(Backfill):
    def run_names(self, asked: Asked, run_day: date) -> bool:
        self.today = run_day
        self.failed_before = frozenset(
            e["key"] for e in self.errors.entries() if "key" in e
        )
        jobs = in_order(self.raw, asked)
        for line in heading(self.raw, asked, jobs):
            self.say(line)
        known = holds(self.raw, asked) - asked.listed
        if jobs and not known and not traded(self.instrument(*jobs[0])):
            self.say(
                f"FYERS gives no candle for {jobs[0][0]}, the first asked: "
                f"the other {len(jobs) - 1} are not asked"
            )
            return False
        self.each(jobs)
        found = len(holds(self.raw, asked))
        self.say(f"{found} of {len(asked.names)} names hold candles")
        return True


def do_unlisted(options, world: World) -> int:
    if not options.dry_run:
        backfill, day = started(options, world, Unlisted)
        asked = asked_of(backfill.raw, backfill.masters, options, world.today())
        done = backfill.run_names(asked, day)
        backfill.say(done_line(backfill))
        return 0 if done else 1
    per_minute = pace(options)
    out = world.path(options.out, "FYERS_OUT", "out")
    raw = Raw(out, world.codec())
    asked = asked_of(raw, masters_for(raw, out), options, world.today())
    jobs = in_order(raw, asked)
    for line in heading(raw, asked, jobs):
        world.write(line)
    first = f"The first asked is {jobs[0][0]}. " if jobs else ""
    minutes = -(-len(jobs) // per_minute)
    world.write(
        f"{first}{plural(len(jobs), 'request')} or more, about "
        f"{plural(minutes, 'minute')} at {per_minute} a minute. Nothing was called."
    )
    return 0
