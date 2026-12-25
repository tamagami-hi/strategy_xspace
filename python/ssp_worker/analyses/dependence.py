import numpy as np
import pyarrow as pa
from scipy import stats

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.bars import bars
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import days_of

NAME = "dependence"
AFTER_LOSS = f"{NAME}.loss_after_loss"
AFTER_WIN = f"{NAME}.loss_after_win"
DIFFERENCE = f"{NAME}.loss_follows_loss"
FOLLOWS = f"{NAME}_follows"
LEVEL = 0.95
UNIT = "fraction"
BASIS = "the traded days in order, a day with no trade or removed skipped"
SHARE_METHOD = "share of the next traded day that lost, after a {} day, over " + BASIS
DIFFERENCE_METHOD = (
    "the share of losing days after a losing day less after a winning day, "
    "Newcombe's 95% interval from the two Wilson intervals"
)
INTERVAL = "Wilson 95% interval"
READING = (
    "a handful of days on either side gives a wide interval; an interval that "
    "spans zero says the days cannot tell"
)
UNKNOWN_DAY = "a day of unknown P&L"
NONE_AFTER = "no {} day is followed by a traded day"
SIDES = {"loss": "losing", "win": "winning"}


def followers(nets: np.ndarray) -> dict[str, tuple[int, int]]:
    before, after = nets[:-1], nets[1:]
    found = {}
    for side, chosen in (("loss", before < 0), ("win", before > 0)):
        found[side] = (int((after[chosen] < 0).sum()), int(chosen.sum()))
    return found


def interval(losses: int, days: int) -> tuple[float, float]:
    found = stats.binomtest(losses, days).proportion_ci(LEVEL, method="wilson")
    return float(found.low), float(found.high)


def share_item(side: str, losses: int, days: int) -> dict:
    method = SHARE_METHOD.format(SIDES[side])
    params = {"losses": losses, "days": days, "interval": INTERVAL}
    if days == 0:
        params["reason"] = NONE_AFTER.format(SIDES[side])
        return item(None, 0, UNIT, method, params)
    ci = list(interval(losses, days))
    return item(losses / days, days, UNIT, method, params, ci)


def difference_item(found: dict[str, tuple[int, int]]) -> dict:
    (lost, after_loss), (won, after_win) = found["loss"], found["win"]
    params = {"reading": READING}
    size = after_loss + after_win
    for side, (_, days) in found.items():
        if days == 0:
            params["reason"] = NONE_AFTER.format(SIDES[side])
            return item(None, size, UNIT, DIFFERENCE_METHOD, params)
    first, second = lost / after_loss, won / after_win
    (low_one, high_one), (low_two, high_two) = (
        interval(lost, after_loss),
        interval(won, after_win),
    )
    gap = first - second
    low = gap - np.hypot(first - low_one, high_two - second)
    high = gap + np.hypot(high_one - first, second - low_two)
    return item(gap, size, UNIT, DIFFERENCE_METHOD, params, [float(low), float(high)])


def unknown(reason: str, size: int) -> Output:
    said = {"reason": reason}
    return Output(
        items={
            AFTER_LOSS: item(None, size, UNIT, SHARE_METHOD.format("losing"), said),
            AFTER_WIN: item(None, size, UNIT, SHARE_METHOD.format("winning"), said),
            DIFFERENCE: item(None, size, UNIT, DIFFERENCE_METHOD, said),
        }
    )


def outputs_of(found: dict[str, tuple[int, int]]) -> tuple[dict, dict]:
    rows = []
    for side, (losses, days) in found.items():
        low, high = interval(losses, days) if days else (None, None)
        share = losses / days if days else None
        rows.append(
            {
                "after": side,
                "days": days,
                "losses": losses,
                "share": share,
                "low": low,
                "high": high,
            }
        )
    figure = bars(
        [f"after a {SIDES[row['after']]} day" for row in rows],
        [100 * (row["share"] or 0.0) for row in rows],
        "Losing days after a losing day and after a winning day",
        "the traded day before",
        "% of the next traded days that lost",
        [f"{row['losses']} of {row['days']} days" for row in rows],
    )
    return {FOLLOWS: pa.Table.from_pylist(rows)}, {FOLLOWS: figure}


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    days = days_of(view)
    if not days.known:
        return unknown(UNKNOWN_DAY, len(days.net))
    found = followers(days.net[days.traded])
    items = {
        AFTER_LOSS: share_item("loss", *found["loss"]),
        AFTER_WIN: share_item("win", *found["win"]),
        DIFFERENCE: difference_item(found),
    }
    tables, figures = outputs_of(found)
    return Output(items=items, tables=tables, figures=figures)


ANALYSIS = Analysis(
    NAME, (AFTER_LOSS, AFTER_WIN, DIFFERENCE), (FOLLOWS,), (FOLLOWS,), compute
)
