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


def kept_twice(options: list[Kept]) -> dict[str, set[date]]:
    under: dict[str, set[date]] = {}
    for item in filter(is_option, options):
        under.setdefault(item.symbol, set()).add(item.expiry)
    return {symbol: expiries for symbol, expiries in under.items() if len(expiries) > 1}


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
    if twice:
        symbol, expiries = min(twice.items())
        under = " and ".join(f"{day}" for day in sorted(expiries))
        look.say(
            f"{named}: {len(twice)} contracts are kept under more than one expiry and "
            f"no symbol master names them, the first {symbol} under {under}"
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
        f"take another expiry; {sum(twice for _, twice in found)} contracts are kept "
        "under more than one. Nothing was written."
    )
