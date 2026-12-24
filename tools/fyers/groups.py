from dataclasses import dataclass
from datetime import date
from pathlib import Path

from tools.fyers.candles import CandleError
from tools.fyers.kept import CONTRACT_ENDPOINTS, Kept, KeptPlaces
from tools.fyers.ladder import Step
from tools.fyers.masters import Master
from tools.fyers.names import folder_name, index_names, roots
from tools.fyers.rawstore import relative
from tools.fyers.universe import VIX, Stage, exchange_of, stages

CHAIN = "CHAIN"
EQUITY = "EQUITY"
FUTURES = "FUTURES"


@dataclass(frozen=True)
class Group:
    segment: str
    exchange: str
    name: str
    symbols: frozenset[str]
    underlying: str
    kind: str
    folder: str

    def selects(self, kept: Kept) -> bool:
        if kept.endpoint == "history":
            return kept.symbol in self.symbols
        return (
            bool(self.underlying)
            and kept.endpoint in CONTRACT_ENDPOINTS
            and kept.underlying == self.underlying
        )

    def selected(self, places: KeptPlaces) -> list[tuple[int, Kept]]:
        owners = {*self.symbols, self.underlying} - {""}
        return [(at, k) for at, k in places.owned(owners) if self.selects(k)]

    def path(self, out: Path, step: Step, day: date, suffix: str) -> Path:
        parts = [
            step.name,
            self.segment,
            self.exchange,
            self.folder,
            f"{day:%Y}",
            f"{day}",
        ]
        return out / relative("/".join(p for p in parts if p), f".bin{suffix}")

    def spill_folder(self, out: Path, step: Step) -> Path:
        place = f"{step.name}/{self.segment}/{self.exchange}/{self.folder or 'ALL'}"
        return out / "_state" / "spill" / relative(place, "")


def holdings(group: Group) -> str:
    return group.underlying or ", ".join(sorted(group.symbols))


def refuse_shared_folders(found: list[Group]) -> None:
    held: dict[tuple[str, str, str], Group] = {}
    for group in found:
        place = (group.segment, group.exchange, group.folder)
        other = held.setdefault(place, group)
        if other != group:
            raise CandleError(
                f"{'/'.join(place)} would hold both {other.name!r} ({holdings(other)})"
                f" and {group.name!r} ({holdings(group)}); no day file is written"
            )


def stage_groups(
    stage: Stage, indices: dict[str, str], underlyings: dict[str, str]
) -> list[Group]:
    found: list[Group] = []
    if stage.spot_kind == "index":
        for symbol in stage.spots:
            name = indices.get(symbol) or symbol.split(":", 1)[1]
            found.append(
                Group(
                    "INDEX",
                    exchange_of(symbol),
                    name,
                    frozenset({symbol}),
                    "",
                    "index",
                    folder_name(name),
                )
            )
    else:
        for exchange in sorted({exchange_of(s) for s in stage.spots}):
            members = frozenset(s for s in stage.spots if exchange_of(s) == exchange)
            found.append(Group(EQUITY, exchange, "", members, "", "equity", ""))
    for underlying in stage.underlyings:
        name = underlyings.get(underlying) or underlying.split(":", 1)[1]
        found.append(
            Group(
                CHAIN,
                exchange_of(underlying),
                name,
                frozenset({underlying, VIX}),
                underlying,
                "",
                folder_name(name),
            )
        )
    return found


def staged(masters: dict[str, Master]) -> dict[int, list[Group]]:
    indices, underlyings = index_names(masters), roots(masters)
    every = {
        stage.number: stage_groups(stage, indices, underlyings)
        for stage in stages(masters)
    }
    refuse_shared_folders([group for found in every.values() for group in found])
    return every


def groups(masters: dict[str, Master], numbers: tuple[int, ...]) -> list[Group]:
    every = staged(masters)
    return [group for n, found in every.items() if n in numbers for group in found]
