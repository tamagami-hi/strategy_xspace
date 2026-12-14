import math
from dataclasses import dataclass

import pyarrow as pa

from ssp_worker.analyses.decisions.costs import (
    ENTRY_ONLY,
    SETTLEMENT,
    kept_days,
    scope_of,
)
from ssp_worker.analyses.decisions.held import Held
from ssp_worker.analyses.decisions.stats import SMALL_SAMPLE, UNKNOWN_TEXT, summary
from ssp_worker.inputs import View
from ssp_worker.report import item

NANO = 10**9
PPB_PER_PERCENT = 10**7
PERCENT = 100
UNKNOWN_NET = "unknown net P&L"
NO_MFE = "no MFE"
BOUGHT = "a bought leg: its closing value at the level is unknown"
NO_SWEEP = "no position could be swept"
NO_HALVES = "the view keeps fewer than 2 days, so it has no halves"
NO_HALF = "a half of the view's days holds no position that could be swept"
NO_FIRED = "no level fired: no position reached any swept level"
NO_FIRED_FIRST = (
    "no level fired in the first half: no position there reached any swept "
    "level, so none is picked"
)
FILL_NONE = (
    "filled at the level: the view sets no slippage percentage, so it fills "
    "better than a stop in a fast move will"
)
FILL_ENTRIES = (
    "filled at the level: the view's slippage percentage reaches its entries only"
)
FILL_SLIPPED = (
    "filled at the level less the view's {}% slippage on the closing value there"
)
IN_SAMPLE_METHOD = (
    "the change in the positions' net P&L from the run as it was at the swept "
    "level with the most net P&L among those some position reached, chosen and "
    "scored on the same positions, so it reads better than it will trade"
)
SPLIT_METHOD = (
    "the swept level with the most net P&L among those some position reached "
    "over the positions entered in the first half of the view's kept days, "
    "scored by its change in net P&L from the run as it was over those entered "
    "in the second half"
)
SWEEP_COLUMNS = (
    ("level", pa.float64()),
    ("stopped", pa.int64()),
    ("positions", pa.int64()),
    ("total_net_pnl", pa.float64()),
    ("mean_net_pnl", pa.float64()),
    ("low", pa.float64()),
    ("high", pa.float64()),
    ("change", pa.float64()),
    ("best_in_sample", pa.bool_()),
)


@dataclass(frozen=True)
class Fill:
    ppb: int | None
    scope: str

    @property
    def exits(self) -> bool:
        return self.ppb is not None and self.scope != ENTRY_ONLY

    @property
    def text(self) -> str:
        if self.ppb is None:
            return FILL_NONE
        if not self.exits:
            return FILL_ENTRIES
        return FILL_SLIPPED.format(f"{self.ppb / PPB_PER_PERCENT:g}")


@dataclass(frozen=True)
class Sweep:
    worst: bool
    levels: tuple
    fill: Fill


def fill_of(view: View) -> Fill:
    return Fill(view.record["settings"].get("slippage_pct_ppb"), scope_of(view))


def own_exit_slippage(row: Held, fill: Fill) -> float:
    return (
        sum(
            fill.ppb * leg["exit_price"] * leg["quantity"]
            for leg in row.legs
            if leg["exit_reason"] != SETTLEMENT and leg["exit_fill_id"] is not None
        )
        / NANO
    )


def reached(row: Held, level: float, sweep: Sweep) -> bool:
    if sweep.worst:
        return row.mae <= -level * row.credit
    return row.mfe >= level * row.credit


def at_level(row: Held, level: float, sweep: Sweep) -> float:
    booked = (-1 if sweep.worst else 1) * level * row.credit
    costs = row.costs
    if sweep.fill.exits:
        closing = row.credit - booked
        costs += sweep.fill.ppb * closing / NANO - own_exit_slippage(row, sweep.fill)
    return booked - costs


def change(row: Held, level: float, sweep: Sweep) -> float:
    return at_level(row, level, sweep) - row.net if reached(row, level, sweep) else 0.0


def sweepable(held: list[Held], sweep: Sweep) -> tuple[list[Held], dict]:
    kept, left_out = [], {}
    for row in held:
        why = None
        if math.isnan(row.net) or math.isnan(row.gross):
            why = UNKNOWN_NET
        elif not sweep.worst and math.isnan(row.mfe):
            why = NO_MFE
        elif sweep.fill.exits and any(leg["side"] > 0 for leg in row.legs):
            why = BOUGHT
        if why is None:
            kept.append(row)
        else:
            left_out[why] = left_out.get(why, 0) + 1
    return kept, dict(sorted(left_out.items()))


def fired(held: list[Held], sweep: Sweep) -> list[float]:
    return [
        level
        for level in sweep.levels
        if any(reached(row, level, sweep) for row in held)
    ]


def best(held: list[Held], sweep: Sweep) -> tuple[float, float] | None:
    found = [
        (sum(change(row, level, sweep) for row in held), level)
        for level in fired(held, sweep)
    ]
    if not found:
        return None
    top = max(total for total, _ in found)
    return next((level, total) for total, level in found if total == top)


def swept(held: list[Held], sweep: Sweep) -> list[dict]:
    if not held:
        return []
    own = sum(row.net for row in held)
    days = [row.entry_date for row in held]
    rows = []
    for level in sweep.levels:
        nets = [
            at_level(row, level, sweep) if reached(row, level, sweep) else row.net
            for row in held
        ]
        found = summary(nets, days)
        rows.append(
            {
                "level": level,
                "stopped": sum(1 for row in held if reached(row, level, sweep)),
                "positions": len(held),
                "total_net_pnl": found["total_net_pnl"],
                "mean_net_pnl": found["mean_net_pnl"],
                "low": found["low"],
                "high": found["high"],
                "change": found["total_net_pnl"] - own,
            }
        )
    top = best(held, sweep)
    return [
        row | {"best_in_sample": top is not None and row["level"] == top[0]}
        for row in rows
    ]


def table(rows: list[dict]) -> pa.Table:
    return pa.Table.from_pylist(rows, schema=pa.schema(list(SWEEP_COLUMNS)))


def halves(view: View, held: list[Held]):
    days = [row["date"] for row in kept_days(view)]
    if len(days) < 2:
        return NO_HALVES
    middle = days[len(days) // 2]
    first = [row for row in held if row.entry_date < middle]
    second = [row for row in held if row.entry_date >= middle]
    if not first or not second:
        return NO_HALF
    return first, second, len(days) // 2, len(days)


def percent(level: float) -> str:
    return f"{level * PERCENT:g}% of the credit"


def small(first: list, second: list, counted: str) -> str:
    if min(len(first), len(second)) >= SMALL_SAMPLE:
        return ""
    return f"; fewer than {SMALL_SAMPLE} {counted} in a half: it may not hold"


def split_item(view, held, sweep, n, params) -> dict:
    found = halves(view, held)
    if isinstance(found, str):
        return item(None, n, "paise", SPLIT_METHOD, params | {"reason": found})
    first, second, picked_days, days = found
    picked = best(first, sweep)
    if picked is None:
        return item(None, n, "paise", SPLIT_METHOD, params | {"reason": NO_FIRED_FIRST})
    level, first_change = picked
    scored = sum(change(row, level, sweep) for row in second)
    reading = (
        f"picked at {percent(level)} on the first {picked_days} of {days} days "
        f"({len(first)} {params['counted']}), scored on the other "
        f"{days - picked_days} ({len(second)}); {sweep.fill.text}"
        f"{small(first, second, params['counted'])}"
    )
    return item(
        scored,
        len(first) + len(second),
        "paise",
        SPLIT_METHOD,
        params
        | {
            "level": level,
            "first_half_change": first_change,
            "first_days": picked_days,
            "second_days": days - picked_days,
            "reading": reading,
        },
    )


def sweep_items(view: View, held: list[Held], sweep: Sweep, counted: str):
    kept, left_out = sweepable(held, sweep)
    n = len(held)
    params = {"counted": counted, "left_out": left_out}
    reason = None
    if left_out.get(UNKNOWN_NET):
        reason = UNKNOWN_TEXT.format(counted, left_out[UNKNOWN_NET], n)
    elif not kept:
        reason = NO_SWEEP
    if reason is not None:
        params |= {"reason": reason}
        return (
            item(None, n, "paise", IN_SAMPLE_METHOD, params),
            item(None, n, "paise", SPLIT_METHOD, params),
        )
    split = split_item(view, kept, sweep, n, params)
    picked = best(kept, sweep)
    if picked is None:
        unfired = params | {"reason": NO_FIRED}
        return item(None, len(kept), "paise", IN_SAMPLE_METHOD, unfired), split
    level, total = picked
    reading = f"at {percent(level)}, chosen and scored on the same {counted}; "
    found = item(
        total,
        len(kept),
        "paise",
        IN_SAMPLE_METHOD,
        params
        | {"level": level, "in_sample": True, "reading": reading + sweep.fill.text},
    )
    return found, split
