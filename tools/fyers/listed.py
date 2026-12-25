import json
from dataclasses import dataclass
from datetime import date
from statistics import median

from tools.fyers.answers import contract_lists
from tools.fyers.rawstore import Raw
from tools.fyers.universe import EXPIRED_FROM, exchange_of

CONTRACTS = "contracts"
CONTRACTS_AGAIN = "contracts-again"
INDEX_ENDING = "-INDEX"
LISTS_EACH_SIDE = 3
SHORT_UNDER_ONE_IN = 4
Lists = tuple[list[str], list[str]]
Sizes = dict[str, dict[date, int]]


@dataclass(frozen=True)
class Short:
    underlying: str
    expiry: date
    held: int
    usual: int


def contracts_key(underlying: str, expiry: date) -> str:
    return f"lists/{CONTRACTS}/{underlying}/{expiry}"


def again_key(underlying: str, expiry: date) -> str:
    return f"lists/{CONTRACTS_AGAIN}/{underlying}/{expiry}"


def count(lists: Lists) -> int:
    options, futures = lists
    return len({*options, *futures})


def kinds(lists: Lists) -> list[tuple[str, str]]:
    options, futures = lists
    return [(s, "future") for s in futures] + [(s, "option") for s in options]


def kept_list(raw: Raw, key: str) -> Lists | None:
    text = raw.text(key)
    return None if text is None else contract_lists(json.loads(text))


def fuller(raw: Raw, underlying: str, expiry: date, first: Lists) -> Lists:
    again = kept_list(raw, again_key(underlying, expiry))
    return first if again is None or count(again) <= count(first) else again


def kept_contracts(raw: Raw, underlying: str, expiry: date) -> Lists | None:
    first = kept_list(raw, contracts_key(underlying, expiry))
    return None if first is None else fuller(raw, underlying, expiry, first)


def sizes(raw: Raw) -> Sizes:
    found: Sizes = {}
    for entry in raw.entries():
        if not entry["key"].startswith(f"lists/{CONTRACTS}/"):
            continue
        _, _, underlying, expiry = entry["key"].split("/")
        stock = not underlying.endswith(INDEX_ENDING)
        if stock and exchange_of(underlying) in EXPIRED_FROM:
            held = found.setdefault(underlying, {})
            held[date.fromisoformat(expiry)] = entry["candles"]
    return found


def usual_size(held: dict[date, int], expiry: date) -> int:
    days = sorted(held)
    at = days.index(expiry)
    before = days[max(0, at - LISTS_EACH_SIDE) : at]
    after = days[at + 1 : at + 1 + LISTS_EACH_SIDE]
    return int(median([held[day] for day in (*before, *after)] or [0]))


def under_its_share(size: int, usual: int) -> bool:
    return size * SHORT_UNDER_ONE_IN < usual


def short_lists(raw: Raw, held: Sizes) -> list[Short]:
    found = []
    for underlying, by_expiry in held.items():
        for expiry, size in by_expiry.items():
            usual = usual_size(by_expiry, expiry)
            if not under_its_share(size, usual):
                continue
            first = kept_list(raw, contracts_key(underlying, expiry))
            if first is not None and not first[1]:
                found.append(Short(underlying, expiry, count(first), usual))
    return sorted(found, key=lambda short: (short.expiry, short.underlying))


def still_short(short: Short, lists: Lists) -> bool:
    return not lists[1] or under_its_share(count(lists), short.usual)
