import bisect
import math
from dataclasses import dataclass
from datetime import date
from itertools import combinations

from ssp_worker.inputs import View
from ssp_worker.series import LEGS, NANO_PER_PAISA, POSITIONS

MOST_CANDIDATES = 12


def number(value, scale: float = 1.0) -> float:
    return math.nan if value is None else float(value) / scale


@dataclass(frozen=True)
class Held:
    position: int
    entry_ts: int
    entry_date: date
    dte: float
    net: float
    gross: float
    mae: float
    mfe: float
    legs: tuple[dict, ...] | None

    @property
    def credit(self) -> float:
        if self.legs is None or any(leg["entry_price"] is None for leg in self.legs):
            return math.nan
        return float(
            sum(
                -leg["side"] * leg["entry_price"] * leg["quantity"] for leg in self.legs
            )
        )

    @property
    def underlying(self) -> str | None:
        names = {leg["underlying"] for leg in self.legs or ()}
        return names.pop() if len(names) == 1 else None

    @property
    def costs(self) -> float:
        return self.gross - self.net


@dataclass(frozen=True)
class Book:
    held: tuple[Held, ...]
    counted: str
    unmatched: int

    @property
    def nets(self):
        return [row.net for row in self.held]

    @property
    def unknown(self) -> int:
        return sum(1 for row in self.held if math.isnan(row.net))


def held_of(row: dict, legs) -> Held:
    return Held(
        position=row.get("position", row.get("trade_id")),
        entry_ts=row["entry_ts"],
        entry_date=row["entry_date"],
        dte=number(row["dte"]),
        net=number(row["net_pnl"], NANO_PER_PAISA),
        gross=number(row["gross_pnl"]),
        mae=number(row["mae"]),
        mfe=number(row["mfe"]),
        legs=legs,
    )


def fits(position: dict, group: tuple[dict, ...]) -> bool:
    if min(leg["entry_ts"] for leg in group) != position["entry_ts"]:
        return False
    exits = [leg["exit_ts"] for leg in group]
    if position["exit_ts"] is None:
        if None not in exits:
            return False
    elif None in exits or max(exits) != position["exit_ts"]:
        return False
    if position["gross_pnl"] is None:
        return True
    grosses = [leg["gross_pnl"] for leg in group]
    return None not in grosses and sum(grosses) == position["gross_pnl"]


def inside(position: dict, leg: dict) -> bool:
    end = position["exit_ts"]
    if end is None:
        return True
    return leg["exit_ts"] is not None and leg["exit_ts"] <= end


def candidates(position: dict, legs: list, starts: list, free: list) -> list:
    found = []
    at = bisect.bisect_left(starts, position["entry_ts"])
    end = position["exit_ts"]
    while at < len(legs) and len(found) < MOST_CANDIDATES:
        leg = legs[at]
        if end is not None and leg["entry_ts"] > end:
            break
        if free[at] and inside(position, leg):
            found.append(at)
        at += 1
    return found


def matched(positions: list, legs: list) -> list:
    starts = [leg["entry_ts"] for leg in legs]
    free = [True] * len(legs)
    found = []
    for position in positions:
        places = candidates(position, legs, starts, free)
        groups = [
            group
            for group in combinations(places, position["legs"])
            if fits(position, tuple(legs[place] for place in group))
        ]
        if len(groups) != 1:
            found.append(None)
            continue
        for place in groups[0]:
            free[place] = False
        found.append(tuple(legs[place] for place in groups[0]))
    return found


def book_of(view: View) -> Book:
    legs = sorted(
        view.trades.to_pylist(), key=lambda row: (row["entry_ts"], row["trade_id"])
    )
    if view.positions is None:
        held = tuple(held_of(leg, (leg,)) for leg in legs)
        return Book(held, LEGS, 0)
    positions = sorted(
        view.positions.to_pylist(), key=lambda row: (row["entry_ts"], row["position"])
    )
    found = matched(positions, legs)
    held = tuple(held_of(row, group) for row, group in zip(positions, found))
    return Book(held, POSITIONS, sum(1 for group in found if group is None))
