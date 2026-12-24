import json
from collections.abc import Callable
from dataclasses import asdict, dataclass
from datetime import date, datetime
from pathlib import Path

from tools.fyers.backfill import Backfill
from tools.fyers.chain import is_option
from tools.fyers.client import RETRIES
from tools.fyers.coverage import LIVE_ENDPOINTS
from tools.fyers.dayfile import write_bytes
from tools.fyers.fetching import Summary, candles_in, key_of
from tools.fyers.greeks import AGAIN, GREEKS
from tools.fyers.groups import CHAIN, Group, groups
from tools.fyers.kept import Kept, KeptPlaces, greek_rows, inside
from tools.fyers.ladder import STEPS, Cover
from tools.fyers.masters import Master
from tools.fyers.rawstore import Raw

MINUTE = STEPS[0]


class NoSuchChain(Exception):
    pass


class NotAList(Exception):
    pass


@dataclass(frozen=True)
class Ask:
    key: str
    symbol: str
    start: int
    end: int
    live: bool


def again_key(item: Kept) -> str:
    place = f"{item.underlying}/{item.expiry}"
    return key_of(MINUTE.name, AGAIN, place, item.symbol, f"{item.start}-{item.end}")


def chains_of(
    masters: dict[str, Master], numbers: tuple[int, ...], name: str
) -> list[Group]:
    found = [
        group
        for group in groups(masters, numbers)
        if group.segment == CHAIN and name in ("", group.name, group.underlying)
    ]
    if name and not found:
        raise NoSuchChain(f"no chain named {name} in stages {list(numbers)}")
    return found


def series(item: Kept) -> tuple[str, date | None, str]:
    return item.underlying, item.expiry, item.symbol


def asks_of(
    raw: Raw,
    chains: list[Group],
    span: tuple[date, date] | None,
    today: date,
    say: Callable[[str], None],
) -> list[Ask]:
    places = KeptPlaces(raw, MINUTE)
    found: dict[int, Ask] = {}
    for chain in dict.fromkeys(chains):
        placed = {k: at for at, k in chain.selected(places) if is_option(k)}
        asks = chain_asks(raw, list(placed), span, today, say)
        found.update({placed[item]: ask for item, ask in asks})
    return [ask for _, ask in sorted(found.items())]


def chain_asks(
    raw: Raw,
    options: list[Kept],
    span: tuple[date, date] | None,
    today: date,
    say: Callable[[str], None],
) -> list[tuple[Kept, Ask]]:
    with_greeks: dict[tuple, list[Kept]] = {}
    for k in options:
        if k.endpoint == GREEKS:
            with_greeks.setdefault(series(k), []).append(k)
    found = []
    for item in inside(options, *span) if span else options:
        key = again_key(item)
        if key in raw.done or not raw.candles(item.key):
            continue
        live = item.endpoint in LIVE_ENDPOINTS
        answered = with_greeks.get(series(item), [])
        reached = any(k.start <= item.end <= k.end for k in answered)
        if live and (item.expiry >= today or reached):
            continue
        if not live and (item.endpoint != GREEKS or greek_rows(raw, item, say) != 0):
            continue
        found.append((item, Ask(key, item.symbol, item.start, item.end, live)))
    return found


def save_list(path: Path, asks: list[Ask], at: datetime) -> None:
    saved = {"saved_at": at.isoformat(), "requests": [asdict(ask) for ask in asks]}
    write_bytes(path, json.dumps(saved, indent=1).encode())


def listed_ask(request: dict) -> Ask:
    ask = Ask(
        str(request["key"]),
        str(request["symbol"]),
        int(request["start"]),
        int(request["end"]),
        bool(request["live"]),
    )
    if not ask.key.startswith(f"{MINUTE.name}/{AGAIN}/"):
        raise ValueError(f"{ask.key} is not a Greeks re-ask")
    return ask


def read_list(path: Path) -> tuple[str, list[Ask]]:
    try:
        saved = json.loads(path.read_text())
        return str(saved["saved_at"]), [listed_ask(r) for r in saved["requests"]]
    except (OSError, ValueError, KeyError, TypeError) as error:
        raise NotAList(
            f"{path}: not a list greeks-again --dry-run saved ({error})"
        ) from None


def asked_line(asks: list[Ask]) -> str:
    live = sum(1 for ask in asks if ask.live)
    return (
        f"Greeks asked again: {len(asks)} requests, {len(asks) - live} for answers "
        f"whose Greeks are all null, {live} for contracts kept live at the run date "
        "and expired since."
    )


class GreeksAgain(Backfill):
    def instrument(self, key: str, symbol: str, start: int, end: int) -> list[Cover]:
        retries = 0 if key in self.failed_before else RETRIES
        self.asked(
            key,
            lambda: self.client.expired_history(
                symbol, MINUTE.resolution, start, end, True, retries
            ),
            candles_in,
        )
        return []

    def run_again(self, asks: list[Ask]) -> Summary:
        self.failed_before = frozenset(
            e["key"] for e in self.errors.entries() if "key" in e
        )
        self.each([(ask.key, ask.symbol, ask.start, ask.end) for ask in asks])
        return self.summary
