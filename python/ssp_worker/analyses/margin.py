from collections import Counter
from dataclasses import dataclass
from datetime import datetime, timedelta, timezone

import numpy as np
import pyarrow as pa

from ssp_worker.analyses.attribution import held_reading
from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.margin_known import (
    NAME,
    NEEDS_CAPITAL,
    NEEDS_NET,
    NO_MARGIN,
    has_capital,
    known_items,
)
from ssp_worker.analyses.margin_ratios import CALMAR, SHARPE, calmar_on, sharpe_on
from ssp_worker.analyses.margin_ratios import METHOD as RATIOS
from ssp_worker.figures.lines import drawn
from ssp_worker.figures.margin import stacked
from ssp_worker.headline import drawdowns
from ssp_worker.inputs import InputRefused, Margin, View
from ssp_worker.report import explained, item
from ssp_worker.series import PAISE_PER_RUPEE, days_of, rupees

DAYS = f"{NAME}_days"
FILES = f"{NAME}_files"
STACK = f"{NAME}_stack"
PEAK = f"{NAME}.peak_margin"
SHARE = f"{NAME}.peak_margin_share_of_capital"
MEAN = f"{NAME}.mean_margin"
RETURN = f"{NAME}.return_on_peak_margin"
ANNUALISED = f"{NAME}.return_on_peak_margin_annualised"
DAILY_RETURN = f"{NAME}.mean_daily_return_on_margin"
DRAWDOWN = f"{NAME}.max_drawdown_on_peak_margin"
ABOVE_CAPITAL = f"{NAME}.days_margin_above_capital"
HELD = f"{NAME}.days_held"
UNKNOWN = f"{NAME}.days_unknown"
FIGURES = (
    PEAK,
    SHARE,
    MEAN,
    RETURN,
    ANNUALISED,
    DAILY_RETURN,
    DRAWDOWN,
    SHARPE,
    CALMAR,
    ABOVE_CAPITAL,
)
ITEMS = FIGURES + (HELD, UNKNOWN)
MS_PER_SECOND = 1000
BSE = "BSE"
IST = timezone(timedelta(hours=5, minutes=30))
MISSING = "view/margin.parquet is missing: no margin was worked out for this analysis"
LABEL = "exchange margin, latest published parameters, no broker add-ons"
OF_NSE_CLEARING = "NSE Clearing's figure for a BSE index"
NO_ROWS = "the book held nothing on a kept day"
NO_SESSIONS = "the run has no sessions per year"
NEEDS_MARGIN = "every held day's margin"
PRIOR = "the previous session's end-of-day file stood in until the day's first file"
FLOOR = "a floor: the delivery margin is not in it"
PARTIAL = "the files were stored only in part"
CARRIED = "a long option was carried, whose premium counts only on the day it was paid"
MARKS = {"prior_eod": PRIOR, "partial": PARTIAL, "carries_long_option": CARRIED}
METHOD = {
    PEAK: "the highest of the held days' margins, a day's margin the peak, over its "
    "fills and its files, of SPAN, exposure (ELM) and the premium payable",
    SHARE: "the peak margin over the run's capital",
    MEAN: "the mean of the held days' margins",
    RETURN: "the view's net P&L over the peak margin, added up, never compounded",
    ANNUALISED: "the same, times the sessions per year over the view's sessions",
    DAILY_RETURN: "the mean over the held days of the day's net P&L over its margin",
    DRAWDOWN: "the maximum drawdown of the daily net P&L over the peak margin",
    ABOVE_CAPITAL: "the held days whose margin is above the run's capital",
    HELD: "the days with a position open and market data",
    UNKNOWN: "the held days whose margin is unknown",
} | RATIOS
UNITS = {
    PEAK: "₹",
    MEAN: "₹",
    ABOVE_CAPITAL: "days",
    HELD: "days",
    UNKNOWN: "days",
    SHARPE: "annualised",
    CALMAR: "annualised",
}
RATIO = "ratio"
SMALL = "a day with a small margin reads large, and no equity curve follows from it"
NO_FILE = "no_file"
PLAIN = {
    NO_FILE: "with no SPAN file in force",
    "file_refused": "whose SPAN file was refused",
    "unreadable": "whose SPAN files could not be read",
    "contract_missing": "with a held contract that is not in its file",
    "no_elm": "with no exposure margin rate",
    "not_in_span": "with an equity leg, which SPAN does not margin",
    "no_price": "with a trade of no known exit price",
    "no_session": "with no session hours",
    "too_large": "with an amount past what the file holds",
}
DAY_COLUMNS = pa.schema(
    [
        ("date", pa.date32()),
        ("span", pa.int64()),
        ("elm", pa.int64()),
        ("premium", pa.int64()),
        ("margin", pa.int64()),
        ("peak_ts", pa.int64()),
        ("net_pnl", pa.int64()),
        ("files", pa.string()),
        ("note", pa.string()),
    ]
)
FILE_COLUMNS = pa.schema(
    [
        ("file", pa.string()),
        ("sha256", pa.string()),
        ("days", pa.int64()),
        ("note", pa.string()),
    ]
)
PARTS = {"SPAN": "span", "Exposure (ELM)": "elm", "Premium payable": "premium"}


@dataclass(frozen=True)
class Held:
    rows: list[dict]
    net: dict
    view: View
    record: dict

    @property
    def known(self) -> list[dict]:
        return [row for row in self.rows if row["m_t"] is not None]

    @property
    def complete(self) -> bool:
        return len(self.known) == len(self.rows)

    @property
    def returns_known(self) -> bool:
        of_rows = [self.net.get(row["date"]) for row in self.rows]
        return None not in of_rows and None not in self.net.values()

    @property
    def peak(self) -> int:
        return max(row["m_t"] for row in self.rows)


def margin_of(view: View) -> Margin:
    if view.margin is None:
        raise InputRefused(MISSING)
    return view.margin


def net_by_day(view: View) -> dict:
    days = days_of(view)
    return {
        day: None if np.isnan(net) else int(net)
        for day, net in zip(days.dates, days.net)
    }


def checked(rows: list[dict]) -> None:
    for row in rows:
        if row["m_t"] is None:
            continue
        total = row["span"] + row["elm"] + row["premium"]
        if total != row["m_t"]:
            raise InputRefused(
                f"margin.parquet on {row['date']}: the parts add to {total}, "
                f"not the margin {row['m_t']}"
            )


def label_of(record: dict) -> str:
    return f"{LABEL}; {OF_NSE_CLEARING}" if record["exchange"] == BSE else LABEL


def params_of(record: dict) -> dict:
    return {
        "label": label_of(record),
        "decisions": record["decisions"],
        "not_modelled": record["not_modelled"],
    }


def absent(key: str, held: Held, params: dict, needs: str) -> dict:
    unit = UNITS.get(key, RATIO)
    return item(None, len(held.known), unit, METHOD[key], params, needs=needs)


def figure(key: str, held: Held, value, params: dict, reason: str = NO_MARGIN) -> dict:
    said = explained(params, value, reason)
    unit = UNITS.get(key, RATIO)
    return item(value, len(held.rows), unit, METHOD[key], said)


def reached(held: Held) -> dict:
    row = max(held.rows, key=lambda row: row["m_t"])
    moment = datetime.fromtimestamp(row["peak_ts"] / MS_PER_SECOND, IST)
    said = f"reached on {row['date'].isoformat()} at {moment:%H:%M:%S}"
    floors = sum(1 for row in held.rows if row["excludes"] is not None)
    if floors:
        said += f"; a floor on {floors} of the days, which leave out delivery margin"
    return {"reading": said}


def peak_items(held: Held, params: dict) -> dict:
    margins = [row["m_t"] for row in held.rows]
    mean = sum(margins) / len(margins) / PAISE_PER_RUPEE
    peak = held.peak / PAISE_PER_RUPEE
    capital = held.view.record["capital_paise"]
    if not has_capital(capital):
        share = absent(SHARE, held, params, NEEDS_CAPITAL)
        above = absent(ABOVE_CAPITAL, held, params, NEEDS_CAPITAL)
    else:
        share = figure(SHARE, held, held.peak / capital, params)
        count = sum(1 for margin in margins if margin > capital)
        above = figure(ABOVE_CAPITAL, held, count, params)
    return {
        PEAK: figure(PEAK, held, peak, params | reached(held)),
        SHARE: share,
        MEAN: figure(MEAN, held, mean, params),
        ABOVE_CAPITAL: above,
    }


def annualised(total: float, sessions: int, held: Held) -> float | None:
    per_year = held.view.record["sessions_per_year"]
    return None if per_year is None else total / held.peak * per_year / sessions


def daily_returns(held: Held) -> list[float] | None:
    nets = [held.net.get(row["date"]) for row in held.rows]
    if None in nets:
        return None
    return [net / row["m_t"] for net, row in zip(nets, held.rows) if row["m_t"]]


def daily_item(held: Held, params: dict) -> dict:
    returns = daily_returns(held)
    if returns is None:
        return absent(DAILY_RETURN, held, params, NEEDS_NET)
    whole = len(returns) == len(held.rows)
    value = sum(returns) / len(returns) if whole else None
    return figure(DAILY_RETURN, held, value, params | {"reading": SMALL})


def return_items(held: Held, params: dict) -> dict:
    found = {DAILY_RETURN: daily_item(held, params)}
    keys = (RETURN, ANNUALISED, DRAWDOWN, SHARPE, CALMAR)
    if not held.returns_known:
        return found | {key: absent(key, held, params, NEEDS_NET) for key in keys}
    if held.peak == 0:
        return found | {key: figure(key, held, None, params) for key in keys}
    nets = list(held.net.values())
    total = sum(nets)
    deepest, _ = drawdowns(np.asarray([nets], dtype=np.float64))
    yearly = annualised(total, len(nets), held)
    sharpe = sharpe_on(held.view, held.peak)
    calmar = calmar_on(nets, held.peak, held.view.record["sessions_per_year"])
    return found | {
        SHARPE: figure(
            SHARPE, held, sharpe.value, params | sharpe.params, sharpe.reason
        ),
        CALMAR: figure(CALMAR, held, calmar.value, params, calmar.reason),
        RETURN: figure(RETURN, held, total / held.peak, params),
        ANNUALISED: figure(ANNUALISED, held, yearly, params, NO_SESSIONS),
        DRAWDOWN: figure(DRAWDOWN, held, float(deepest[0]) / held.peak, params),
    }


def figures_of(held: Held, params: dict) -> dict:
    if not held.rows:
        reason = params | {"reason": NO_ROWS}
        return {
            key: item(None, 0, UNITS.get(key, RATIO), METHOD[key], reason)
            for key in FIGURES
        }
    if not held.complete:
        return {key: absent(key, held, params, NEEDS_MARGIN) for key in FIGURES}
    return peak_items(held, params) | return_items(held, params)


def lost_reading(lost: int) -> list[str]:
    if not lost:
        return []
    days, whose = ("day has", "its") if lost == 1 else ("days have", "their")
    shown = f"neither {whose} P&L nor {whose} margin is shown"
    return [f"{lost} more held {days} no market data, so {shown}"]


def held_item(held: Held) -> dict:
    size = len(held.rows)
    kept = held.view.record["kept_days"]
    said = list(held_reading(kept, size).values())
    for mark, words in MARKS.items():
        marked = sum(1 for row in held.rows if row[mark])
        said += [f"on {marked} of them {words}"] if marked else []
    said += lost_reading(held.record["days_lost"])
    params = {"reading": "; ".join(said)} if said else {}
    return item(size, size, UNITS[HELD], METHOD[HELD], params)


def stored_of(stored: dict | None) -> dict | None:
    if stored is None or None in (stored["stored_from"], stored["stored_to"]):
        return None
    return {"from": stored["stored_from"], "to": stored["stored_to"]}


def stored_reading(stored: dict | None) -> str:
    if stored is None:
        return ""
    return f"; SPAN files are stored from {stored['from']} to {stored['to']}"


def unknown_item(held: Held) -> dict:
    reasons = Counter(
        reason
        for row in held.rows
        if row["unknown_reason"] is not None
        for reason in row["unknown_reason"].split(", ")
    )
    count = len(held.rows) - len(held.known)
    said = [
        f"{days} {PLAIN.get(reason, reason)}"
        for reason, days in sorted(reasons.items())
    ]
    params = {"days_by_reason": dict(sorted(reasons.items()))}
    stored = stored_of(held.view.margin.stored) if reasons[NO_FILE] else None
    if stored is not None:
        params["files_stored"] = stored
    if said:
        params["reading"] = ", ".join(said) + stored_reading(stored)
    return item(count, len(held.rows), UNITS[UNKNOWN], METHOD[UNKNOWN], params)


def note_of(row: dict) -> str:
    said = [f"unknown: {row['unknown_detail']}"] if row["unknown_detail"] else []
    said += [words for mark, words in MARKS.items() if row[mark]]
    if row["excludes"] is not None:
        said.append(FLOOR)
    return "; ".join(said)


def days_table(held: Held) -> pa.Table:
    names = ("date", "span", "elm", "premium", "peak_ts", "files")
    rows = [
        {name: row[name] for name in names}
        | {
            "margin": row["m_t"],
            "net_pnl": held.net.get(row["date"]),
            "note": note_of(row),
        }
        for row in held.rows
    ]
    return pa.Table.from_pylist(rows, schema=DAY_COLUMNS)


def files_table(record: dict) -> pa.Table:
    rows = [
        file | {"note": PARTIAL if file["partial"] else ""} for file in record["files"]
    ]
    return pa.Table.from_pylist(rows, schema=FILE_COLUMNS)


def stack_of(held: Held):
    known = held.known
    series = {
        name: [rupees(row[part]) for row in known] for name, part in PARTS.items()
    }
    left_out = len(held.rows) - len(known)
    label = label_of(held.record)
    note = f"{label[0].upper()}{label[1:]}. Not in it: "
    note += f"{', '.join(held.record['not_modelled'])}."
    if left_out:
        note += f" {left_out} of the {len(held.rows)} held days are unknown, not drawn."
    title = "The margin blocked at each held day's peak"
    return stacked([row["date"].isoformat() for row in known], series, title, note)


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    margin = margin_of(view)
    rows = sorted(margin.rows.to_pylist(), key=lambda row: row["date"])
    checked(rows)
    held = Held(rows, net_by_day(view), view, margin.record)
    params = params_of(margin.record)
    items = figures_of(held, params) | known_items(held, params)
    items |= {HELD: held_item(held), UNKNOWN: unknown_item(held)}
    return Output(
        items=items,
        tables={DAYS: days_table(held), FILES: files_table(margin.record)},
        figures=drawn({STACK: stack_of(held)}),
    )


ANALYSIS = Analysis(NAME, ITEMS, (DAYS, FILES), (STACK,), compute)
