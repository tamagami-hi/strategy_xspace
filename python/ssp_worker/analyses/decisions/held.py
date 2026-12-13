import math
from dataclasses import dataclass
from datetime import date

from ssp_worker.inputs import View
from ssp_worker.position_legs import matched
from ssp_worker.series import LEGS, NANO_PER_PAISA, POSITIONS


def number(value, scale: float = 1.0) -> float:
    return math.nan if value is None else float(value) / scale


@dataclass(frozen=True)
class Held:
    position: int
    entry_ts: int
    exit_ts: int | None
    entry_date: date
    dte: float
    net: float
    gross: float
    mae: float
    mfe: float
    legs: tuple[dict, ...] | None
    book: int | None = None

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
        exit_ts=row["exit_ts"],
        entry_date=row["entry_date"],
        dte=number(row["dte"]),
        net=number(row["net_pnl"], NANO_PER_PAISA),
        gross=number(row["gross_pnl"]),
        mae=number(row["mae"]),
        mfe=number(row["mfe"]),
        legs=legs,
        book=row.get("book"),
    )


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
