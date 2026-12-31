from datetime import datetime

import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.attribution import stack
from ssp_worker.figures.lines import drawn, moment_line
from ssp_worker.inputs import InputRefused, View
from ssp_worker.market_hours import IST
from ssp_worker.report import explained, item
from ssp_worker.series import PAISE_PER_RUPEE, rupees

NAME = "attribution"
STACK = f"{NAME}_stack"
BOOK = f"{NAME}_book"
DAYS = f"{NAME}_days"
HELD = f"{NAME}_held"
PARTS = ("delta", "gamma", "theta", "vega", "execution", "residual")
BESIDE = ("unread", "pct_slippage", "charges", "net_pnl")
TOTALS = PARTS + BESIDE
PCT_SLIPPAGE = f"{NAME}.pct_slippage"
RESIDUAL_SHARE = f"{NAME}.residual_share"
COVERAGE = f"{NAME}.coverage"
ITEMS = tuple(f"{NAME}.{part}" for part in TOTALS) + (RESIDUAL_SHARE, COVERAGE)
ONE_PERCENT = 0.01
MS_PER_SECOND = 1000
CLOCK = "%Y-%m-%d %H:%M:%S"
SOURCES = {
    "theta": "time decay",
    "delta": "direction",
    "gamma": "movement",
    "vega": "volatility",
    "execution": "prices filled at",
    "residual": "not explained",
}
METHOD = {
    "delta": "Σ s·q·Δ·ΔF over each step, the Greeks those of its start",
    "gamma": "Σ s·q·½Γ·ΔF² over each step, the Greeks those of its start",
    "theta": "Σ s·q·Θ·days over each step, calendar time",
    "vega": "Σ s·q·ν·Δσ over each step, each strike's own IV at the two reads",
    "execution": "the fills and carried marks against the mid of their own frame",
    "residual": "the day's gross less the five parts, so the identity is exact",
    "unread": "the part of the residual no complete read covers",
    "pct_slippage": "the view's slippage percentage, below gross",
    "charges": "the view's charges, below gross",
    "net_pnl": "gross less the percentage and the charges",
}
BY_THE_CLOCK_METHOD = {
    "theta": "Σ s·q·ν·σ·(what the market's clock leaves of the usual move − 1) over each "
    "step that begins before the expiry day; else Σ s·q·Θ·days, calendar time",
    "vega": "Σ s·q·ν·(what each strike's own IV did beyond the market's clock) over each "
    "step that begins before the expiry day; else Σ s·q·ν·Δσ",
}
SHARE_METHOD = "Σ|residual| over Σ|gross|, the days read"
COVERAGE_METHOD = "complete reads over reads made"
NO_ROWS = "the book held nothing on a kept day"
NO_GROSS = "the days read have no gross"
NO_READS = "no read was made"
NO_PERCENTAGE = "the view sets no slippage percentage"
SOURCE = "source"
MINUTES = "minutes"
SECONDS = "seconds"
FROM_CANDLES = "candles"
TIME_BY = "time_by"
BY_THE_CLOCK = "market_clock"
BY_THE_CALENDAR = "calendar"


def attribution_of(view: View):
    if view.attribution is None:
        raise InputRefused("the view holds no attribution.parquet")
    return view.attribution


def rows_of(table: pa.Table) -> list[dict]:
    return table.to_pylist()


def checked(rows: list[dict]) -> None:
    for row in rows:
        if row["unknown"] is not None:
            continue
        total = sum(row[part] for part in PARTS)
        if total != row["gross_pnl"]:
            raise InputRefused(
                f"attribution.parquet on {row['date']}: the parts add to {total}, "
                f"not the gross {row['gross_pnl']}"
            )


def reasons(rows: list[dict]) -> dict:
    found = {}
    for row in rows:
        if row["unknown"] is not None:
            found[row["unknown"]] = found.get(row["unknown"], 0) + 1
    return found


def source_of(found: str | None) -> str | None:
    if found is None:
        return None
    return MINUTES if found == FROM_CANDLES else SECONDS


def sources_of(view: View, rows: list[dict]) -> list:
    daily = view.daily.select(["date", "data_source"]).to_pylist()
    by_date = {day["date"]: source_of(day["data_source"]) for day in daily}
    return [by_date.get(row["date"]) for row in rows]


def counted(sources: list, minutes_iv: str | None) -> dict:
    found = {}
    for source in sources:
        if source is not None:
            found[source] = found.get(source, 0) + 1
    if not found:
        return {}
    noted = MINUTES in found and minutes_iv is not None
    return {"sources": found} | ({"minutes_iv": minutes_iv} if noted else {})


def told_by(attribution, rows: list[dict]) -> list:
    if attribution.time_by is None:
        return [None] * len(rows)
    by_calendar = attribution.time_by == BY_THE_CALENDAR
    return [
        None
        if row["unknown"] is not None
        else BY_THE_CALENDAR
        if by_calendar or row["date"] in attribution.calendar_days
        else BY_THE_CLOCK
        for row in rows
    ]


def timed(attribution, told: list) -> dict:
    if attribution.time_by is None:
        return {}
    known = [by for by in told if by is not None]
    return {TIME_BY: {by: known.count(by) for by in sorted(set(known))}}


def params_of(record: dict, rows: list[dict]) -> dict:
    unknown = reasons(rows)
    params = {
        "convention": record["convention"],
        "time_basis": record["time_basis"],
        "step_seconds": record["step_seconds"],
        "risk_free_rates": record["risk_free_rates"],
        "days": len(rows),
    }
    return params | ({"unknown_days": unknown} if unknown else {})


def held_reading(kept: int, held: int) -> dict:
    if kept <= held:
        return {}
    said = f"{held} of the view's {kept} kept days held a position"
    return {"reading": f"{said}; a day that held nothing has no row"}


def method_of(part: str, params: dict) -> str:
    by_the_clock = BY_THE_CLOCK in params.get(TIME_BY, {})
    return (BY_THE_CLOCK_METHOD if by_the_clock else METHOD).get(part, METHOD[part])


def total_item(rows: list[dict], part: str, params: dict) -> dict:
    values = [row[part] for row in rows]
    known = [value for value in values if value is not None]
    every_day = len(known) == len(values) and len(values) > 0
    value = sum(known) / PAISE_PER_RUPEE if every_day else None
    reason = NO_ROWS if not rows else f"{len(values) - len(known)} days are unknown"
    said = explained(params, value, reason)
    return item(value, len(known), "₹", method_of(part, params), said)


def pct_item(view: View, rows: list[dict], params: dict) -> dict:
    if view.record["settings"].get("slippage_pct_ppb") is not None:
        return total_item(rows, "pct_slippage", params)
    said = params | {"reason": NO_PERCENTAGE}
    return item(None, 0, "₹", METHOD["pct_slippage"], said)


def share_item(rows: list[dict], params: dict) -> dict:
    read = [row for row in rows if row["unknown"] is None]
    gross = sum(abs(row["gross_pnl"]) for row in read)
    left = sum(abs(row["residual"]) for row in read)
    value = left / gross if gross else None
    said = explained(params, value, NO_GROSS)
    return item(value, len(read), "ratio", SHARE_METHOD, said)


def coverage_item(rows: list[dict], params: dict) -> dict:
    made = sum(row["reads"] + row["reads_unknown"] for row in rows)
    value = sum(row["reads"] for row in rows) / made if made else None
    said = explained(params, value, NO_READS)
    return item(value, made, "ratio", COVERAGE_METHOD, said)


def stack_of(rows: list[dict]):
    dates = [row["date"].isoformat() for row in rows]
    series = {
        name: [rupees(row[part]) for row in rows] for part, name in SOURCES.items()
    }
    below = {
        "slippage percentage": [rupees(row["pct_slippage"]) for row in rows],
        "charges": [rupees(row["charges"]) for row in rows],
    }
    negative = {
        name: [None if value is None else -value for value in values]
        for name, values in below.items()
    }
    net = [rupees(row["net_pnl"]) for row in rows]
    title = "Where each day's profit came from"
    return stack(dates, series | negative, net, title)


def one_percent_gamma(row: dict):
    if row["gamma"] is None or row["forward_paise"] is None:
        return None
    forward = row["forward_paise"] / PAISE_PER_RUPEE
    return 0.5 * row["gamma"] * (ONE_PERCENT * forward) ** 2


def rupee_delta(row: dict):
    if row["delta"] is None or row["forward_paise"] is None:
        return None
    return row["delta"] * row["forward_paise"] / PAISE_PER_RUPEE


HELD_PARTS = {
    f"{HELD}_theta": (
        "Time decay held",
        "₹ for each calendar day",
        lambda row: row["theta"],
    ),
    f"{HELD}_delta": ("Direction held", "₹ of the underlying", rupee_delta),
    f"{HELD}_gamma": ("Movement held", "₹ for a 1% move", one_percent_gamma),
    f"{HELD}_vega": (
        "Volatility held",
        "₹ for each point of volatility",
        lambda row: row["vega"],
    ),
}
HELD_FIGURES = tuple(HELD_PARTS)


def moment_of(row: dict) -> str:
    return datetime.fromtimestamp(row["ts"] / MS_PER_SECOND, IST).strftime(CLOCK)


def held_figures(rows: list[dict]) -> dict:
    moments = [moment_of(row) for row in rows]
    return {
        name: moment_line(moments, [value_of(row) for row in rows], title, unit)
        for name, (title, unit, value_of) in HELD_PARTS.items()
    }


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    attribution = attribution_of(view)
    rows = rows_of(attribution.days)
    checked(rows)
    sources = sources_of(view, rows)
    params = params_of(attribution.record, rows)
    params |= counted(sources, attribution.minutes_iv)
    told = told_by(attribution, rows)
    params |= timed(attribution, told)
    params |= held_reading(view.record["kept_days"], len(rows))
    items = {f"{NAME}.{part}": total_item(rows, part, params) for part in TOTALS}
    items[PCT_SLIPPAGE] = pct_item(view, rows, params)
    items[RESIDUAL_SHARE] = share_item(rows, params)
    items[COVERAGE] = coverage_item(rows, params)
    return Output(
        items=items,
        tables={
            DAYS: attribution.days.append_column(
                SOURCE, pa.array(sources, pa.string())
            ).append_column(TIME_BY, pa.array(told, pa.string())),
            BOOK: attribution.book,
        },
        figures=drawn(
            {STACK: stack_of(rows)} | held_figures(rows_of(attribution.book))
        ),
    )


ANALYSIS = Analysis(NAME, ITEMS, (DAYS, BOOK), (STACK, *HELD_FIGURES), compute)
