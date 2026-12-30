from collections.abc import Callable
from dataclasses import dataclass
from datetime import date
from pathlib import Path

from tools.fyers.chain import Read, read_kept
from tools.fyers.chainfile import chain_header
from tools.fyers.expiries import days_text
from tools.fyers.groups import CHAIN, Group
from tools.fyers.kept import Kept, KeptPlaces, inside, is_option
from tools.fyers.ladder import Step
from tools.fyers.names import month_of
from tools.fyers.ownfiles import OwnFiles
from tools.fyers.rawstore import Raw

Window = tuple[date, date]


@dataclass(frozen=True)
class Look:
    raw: Raw
    out: Path
    step: Step
    window: Window
    files: OwnFiles
    say: Callable[[str], None]


def kept_twice(kept: list[Kept]) -> dict[str, dict[date, int]]:
    under: dict[str, dict[date, set[str]]] = {}
    for item in filter(is_option, kept):
        name = month_of(item.symbol) or item.symbol
        dates = under.setdefault(name, {})
        dates.setdefault(item.expiry, set()).add(item.symbol)
    return {
        name: {day: len(dates[day]) for day in sorted(dates)}
        for name, dates in sorted(under.items())
        if len(dates) > 1
    }


def moves_of(look: Look, group: Group, read: Read) -> dict[tuple, list[date]]:
    found: dict[tuple[str, str], list[date]] = {}
    for day, (_, own) in read.expiries.changes(look.window).items():
        path = group.path(look.out, look.step, day, look.files.codec.suffix)
        if not look.files.is_own(path):
            continue
        held = chain_header(path.read_bytes(), look.files.codec).expiry_date
        if held != f"{own}":
            found.setdefault((held, f"{own or 'none'}"), []).append(day)
    return found


def group_changes(look: Look, group: Group, index: list[Kept]) -> tuple[int, int]:
    named = f"{look.step.name} {group.segment} {group.exchange} {group.name}"
    read = read_kept(look.raw, group, index, look.window, look.say)
    moves = moves_of(look, group, read)
    for (held, own), changed in moves.items():
        look.say(f"{named}: expiry {held} becomes {own}{days_text(changed)}")
    for line in read.expiries.lines(look.window) if moves else ():
        look.say(f"{named}: {line}")
    twice = kept_twice(inside(read.mine, *look.window))
    for name, dates in twice.items():
        under = " and ".join(f"{day} ({count})" for day, count in dates.items())
        look.say(
            f"{named}: {name} is kept under {under}, and no symbol master names it"
        )
    return sum(map(len, moves.values())), len(twice)


def count_changes(look: Look, chosen: list[Group], places: KeptPlaces) -> str:
    chains = [group for group in chosen if group.segment == CHAIN]
    found = [
        group_changes(look, group, [item for _, item in group.selected(places)])
        for group in chains
    ]
    changed = [days for days, _ in found if days]
    return (
        f"{sum(changed)} day files of {len(changed)} of {len(chains)} chains would "
        f"take another expiry; {sum(twice for _, twice in found)} months or weekly "
        "contracts are kept under more than one. Nothing was written."
    )
