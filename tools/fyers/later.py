from collections.abc import Callable, Iterable
from dataclasses import dataclass, replace

from tools.fyers.groups import CHAIN, EQUITY, Group, holdings, stage_groups, staged
from tools.fyers.masters import Master
from tools.fyers.names import folder_name, index_names, roots
from tools.fyers.universe import VIX, exchange_of, stages

LEFT_STAGE = 8
LEFT_FOUND = "left-fno.txt"
INDICES, STOCKS = 2, 4


@dataclass(frozen=True)
class Later:
    masters: dict[str, Master]
    left: tuple[str, ...] = ()


def place_of(group: Group) -> str:
    return f"{group.segment}/{group.exchange}/{group.folder}"


def without_series(symbol: str) -> str:
    return symbol.rsplit("-", 1)[0]


def left_group(symbol: str, spots: frozenset[str]) -> Group:
    stock = without_series(symbol)
    name = stock.split(":", 1)[1]
    cash = {s for s in spots if without_series(s) == stock}
    symbols = frozenset({symbol, VIX, *cash})
    exchange = exchange_of(symbol)
    return Group(CHAIN, exchange, name, symbols, symbol, "", folder_name(name))


def new_groups(
    masters: dict[str, Master], newest: dict[str, Master], indices: list[str]
) -> dict[int, list[Group]]:
    begun = {stage.number: stage for stage in stages(masters)}
    names, underlyings = index_names(newest), roots(newest)
    found = {}
    for stage in stages(newest):
        if stage.number not in (INDICES, STOCKS):
            continue
        held = begun[stage.number].underlyings
        since = replace(
            stage,
            spots=tuple(indices) if stage.number == INDICES else (),
            underlyings=tuple(u for u in stage.underlyings if u not in held),
        )
        found[stage.number] = stage_groups(since, names, underlyings)
    return found


def with_cash(group: Group, cash: Iterable[str]) -> Group:
    if group.segment != EQUITY:
        return group
    mine = {symbol for symbol in cash if exchange_of(symbol) == group.exchange}
    return replace(group, symbols=group.symbols | mine)


def fitting(
    found: list[Group], held: dict[str, Group], say: Callable[[str], None]
) -> list[Group]:
    kept = []
    for group in found:
        holder = held.setdefault(place_of(group), group)
        if holdings(holder) == holdings(group):
            kept.append(group)
            continue
        say(
            f"{place_of(group)} holds {holdings(holder)};"
            f" the files of {holdings(group)} are not written"
        )
    return kept


def every_group(
    masters: dict[str, Master],
    numbers: tuple[int, ...],
    later: Later,
    spots: frozenset[str],
    say: Callable[[str], None],
) -> list[Group]:
    begun = staged(masters)
    named = {s for stage in stages(masters) for s in stage.spots}
    new = sorted(spots - named)
    indices = [symbol for symbol in new if symbol.endswith("-INDEX")]
    cash = set(new) - set(indices)
    held = {place_of(g): g for found in begun.values() for g in found}
    more = new_groups(masters, later.masters, indices)
    more[LEFT_STAGE] = [left_group(symbol, spots) for symbol in later.left]
    return [
        group
        for number in sorted({*begun, *more} & set(numbers))
        for group in (
            *(with_cash(g, cash) for g in begun.get(number, [])),
            *fitting(more.get(number, []), held, say),
        )
    ]
