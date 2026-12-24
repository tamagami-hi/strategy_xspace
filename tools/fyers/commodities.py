from collections.abc import Mapping
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from datetime import date, timedelta
from types import MappingProxyType

from tools.fyers.backfill import Backfill
from tools.fyers.coverage import LIVE_ENDPOINTS, REFUSED_STOP, stops_in
from tools.fyers.fetching import Summary
from tools.fyers.ist import day_end, day_start, ist_day, windows
from tools.fyers.ladder import STEPS, Cover, Step
from tools.fyers.masters import MCX, Master
from tools.fyers.topup import Series, Span, held_until
from tools.fyers.universe import OPTION_SIDES, Contract, listings

FUTURES_STAGE, OPTIONS_STAGE = 6, 7
KINDS = {FUTURES_STAGE: "future", OPTIONS_STAGE: "option"}
COMMODITY_STAGES = tuple(KINDS)
LISTED_FROM = date(2018, 10, 11)
FIRST_NAMES = ("CRUDEOIL", "NATURALGAS", "GOLD", "SILVER")
ONE_DAY = timedelta(days=1)
FINEST = STEPS[:1]


@dataclass(frozen=True)
class Commodity:
    name: str
    asked_as: str | None
    contracts: tuple[Contract, ...]


def rank(root: str) -> tuple[int, str]:
    first = root in FIRST_NAMES
    return (FIRST_NAMES.index(root) if first else len(FIRST_NAMES), root)


def commodities(masters: dict[str, Master], today: date) -> tuple[Commodity, ...]:
    held: dict[str, list[Contract]] = {}
    for item in listings(masters, MCX):
        if item.expiry is None or item.expiry < today:
            continue
        kind = "option" if item.side in OPTION_SIDES else "future"
        name = f"MCX:{item.underlying}"
        contract = Contract(item.symbol, name, item.expiry, kind)
        held.setdefault(item.underlying, []).append(contract)
    return tuple(
        commodity(f"MCX:{root}", held[root], today) for root in sorted(held, key=rank)
    )


def commodity(name: str, contracts: list[Contract], today: date) -> Commodity:
    ordered = tuple(sorted(contracts, key=lambda c: (c.expiry, c.symbol)))
    futures = (c.symbol for c in ordered if c.kind == "future" and c.expiry > today)
    return Commodity(name, next(futures, None), ordered)


def through(span: Span) -> date:
    return min(span.last, span.today - ONE_DAY)


def expected_lines(
    masters: dict[str, Master], numbers: tuple[int, ...], span: Span
) -> list[str]:
    found = commodities(masters, through(span) + ONE_DAY)
    counts = {
        n: sum(c.kind == KINDS[n] for item in found for c in item.contracts)
        for n in numbers
    }
    return [
        f"Stage {n}, MCX {KINDS[n]}s: {count} live contracts to {through(span)}, and "
        f"those expired since {LISTED_FROM}, which FYERS lists only when it is asked"
        for n, count in counts.items()
    ]


class CommodityWalk(Backfill):
    gap_steps = ()
    spelled: Mapping[str, str] = MappingProxyType({})

    def asked_as(self, underlying: str) -> str:
        return self.spelled.get(underlying, underlying)

    def instrument(
        self,
        symbol: str,
        kind: str,
        endpoint: str,
        boundary: int,
        steps: tuple[Step, ...],
        place: str = "",
        since: int | None = None,
    ) -> list[Cover]:
        if since is None:
            return super().instrument(symbol, kind, endpoint, boundary, steps, place)
        if self.readable(symbol, place):
            fetch = self.fetcher(symbol, endpoint, {}, None, place)
            span = (ist_day(since), ist_day(boundary - 1))
            for first, last in windows(*span, steps[0].span_days):
                fetch(steps[0], day_start(first), day_end(last))
        return []

    def together(self, work, items: list[tuple]) -> list:
        pool = ThreadPoolExecutor(self.workers)
        try:
            return list(pool.map(lambda item: work(*item), items))
        finally:
            pool.shutdown(wait=True, cancel_futures=True)

    def expired(self, found: tuple[Commodity, ...], kind: str) -> list[tuple]:
        named = [item.name for item in found if item.asked_as is not None]
        listed = self.together(self.expiries, [(n, LISTED_FROM) for n in named])
        for name, days in zip(named, listed, strict=True):
            if not days:
                self.say(f"{name}: FYERS listed no expired contracts")
        pairs = [
            (n, day) for n, days in zip(named, listed, strict=True) for day in days
        ]
        newest_first = sorted(pairs, key=lambda pair: pair[1], reverse=True)
        contracts = self.together(self.contract_list, newest_first)
        return [
            (s, kind, "expired", day_start(day + ONE_DAY), FINEST, f"{name}/{day}")
            for (name, day), held in zip(newest_first, contracts, strict=True)
            for s, listed_kind in held
            if listed_kind == kind
        ]

    def walked(self, contract: Contract, place: str) -> bool:
        stops = stops_in(self.cover_path(contract.kind, place, contract.symbol))
        return (
            stops is not None
            and stops.endpoint in LIVE_ENDPOINTS
            and stops.by_step.get(FINEST[0].name, REFUSED_STOP) != REFUSED_STOP
        )

    def live(
        self,
        found: tuple[Commodity, ...],
        kind: str,
        last: date,
        held: dict[Series, int],
    ) -> list[tuple]:
        jobs = []
        boundary = day_start(last + ONE_DAY)
        for item in found:
            for c in item.contracts:
                if c.kind != kind or c.expiry <= last:
                    continue
                place = f"{c.underlying}/{c.expiry}"
                job = (c.symbol, kind, "history-oi", boundary, FINEST, place)
                asked_to = held.get((c.underlying, c.expiry, c.symbol))
                if asked_to is None or not self.walked(c, place):
                    jobs.append(job)
                elif asked_to + 1 < boundary:
                    jobs.append((*job, asked_to + 1))
        return jobs

    def run_commodities(self, numbers: tuple[int, ...], span: Span) -> Summary:
        self.today = span.today
        self.failed_before = frozenset(
            e["key"] for e in self.errors.entries() if "key" in e
        )
        found = commodities(self.masters, span.today)
        self.spelled = {c.name: c.asked_as for c in found if c.asked_as is not None}
        last, names = through(span), {item.name for item in found}
        held = held_until(self.raw, lambda k: k.underlying in names and k.expiry > last)
        for number in numbers:
            kind = KINDS[number]
            self.say(f"Stage {number}: MCX {kind}s, {LISTED_FROM} to {last}")
            live = self.live(found, kind, last, held)
            expired = self.expired(found, kind)
            self.say(f"MCX {kind}s: {len(live)} live, {len(expired)} expired contracts")
            self.each(live + expired)
        return self.summary
