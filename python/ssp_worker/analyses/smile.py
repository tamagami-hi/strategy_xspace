from collections import Counter

import numpy as np

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.lines import drawn, lines
from ssp_worker.inputs import InputRefused, Smile, View
from ssp_worker.report import explained, item

NAME = "smile"
MOMENTS = ("open", "entry", "close")
MEASURES = ("risk_reversal", "butterfly", "slope")
NEEDS_CHAIN = "index chain"
MISSING = "view/smile.parquet is missing: no market read ran for this analysis"
NO_KNOWN = "no row of this moment knows this measure"
ENTRY = "entry"
PLAIN = {
    "no_frame": "with no frame at that moment",
    "axis_untrusted": "on a schema-1 axis, whose strikes may be the wrong ones",
    "no_rate": "with no risk-free rate in force",
    "unclassified": "on an underlying no exchange classifies",
    "no_session": "with no session in force",
    "expired": "at or after the expiry",
    "no_forward": "with no forward from the quotes",
    "no_atm": "with no IV at the forward",
    "call_gap": "with a gap in the quotes at the 25-delta call",
    "put_gap": "with a gap in the quotes at the 25-delta put",
    "call_unreached": "where the 25-delta call lies beyond the strikes captured",
    "put_unreached": "where the 25-delta put lies beyond the strikes captured",
    "no_market_data": "that would not open",
}
METHODS = {
    "risk_reversal": "median over days of the 25-delta call's IV less the put's",
    "butterfly": (
        "median over days of the mean of the 25-delta IVs less the IV at the forward"
    ),
    "slope": (
        "median over days of the least-squares slope of IV on "
        "ln(K/F) / (the IV at the forward × √T)"
    ),
}
UNITS = {
    "risk_reversal": "annualised",
    "butterfly": "annualised",
    "slope": "annualised per standard deviation",
}
LEGEND = {
    "risk_reversal": "25-delta risk reversal",
    "butterfly": "25-delta butterfly",
    "slope": "Slope",
}
TITLES = {
    "open": "The smile at the session's first captured second, by day",
    "entry": "The smile at the day's first entry, by day",
    "close": "The smile at the session's last captured second, by day",
}


def key(measure: str, moment: str) -> str:
    return f"{NAME}.{measure}_{moment}"


def reading_of(known: int, rows: list[dict], measure: str, moment: str, kept: int):
    unread = Counter(
        row["unknown"]
        for row in rows
        if row[measure] is None and row["unknown"] is not None
    )
    left = [
        f"{count} {PLAIN.get(reason, reason)}"
        for reason, count in sorted(unread.items())
    ]
    if moment == ENTRY and kept > len(rows):
        left.insert(0, f"{kept - len(rows)} had no entry")
    if not left:
        return {}
    return {
        "reading": f"{known} of the view's {kept} kept days read: {', '.join(left)}"
    }


def measure_item(rows: list[dict], measure: str, moment: str, smile: Smile) -> dict:
    known = [row[measure] for row in rows if row[measure] is not None]
    value = float(np.median(known)) if known else None
    reasons = Counter(row["unknown"] for row in rows if row["unknown"] is not None)
    params = {
        "moment": moment,
        "days": len(rows),
        "unknown": dict(sorted(reasons.items())),
        "risk_free_rates": smile.record["risk_free_rates"],
    }
    kept = smile.record["days_kept"]
    params |= reading_of(len(known), rows, measure, moment, kept)
    said = explained(params, value, NO_KNOWN)
    return item(value, len(known), UNITS[measure], METHODS[measure], said)


def figure_of(rows: list[dict], moment: str):
    dates = [row["date"].isoformat() for row in rows]
    series = {LEGEND[measure]: [row[measure] for row in rows] for measure in MEASURES}
    return lines(dates, series, TITLES[moment], "trading day", "annualised")


def needs_chain() -> dict:
    return {
        key(measure, moment): item(
            None, 0, UNITS[measure], METHODS[measure], needs=NEEDS_CHAIN
        )
        for moment in MOMENTS
        for measure in MEASURES
    }


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    smile = view.smile
    if smile is None:
        raise InputRefused(MISSING)
    if not smile.record["has_chain"]:
        return Output(items=needs_chain())
    rows = smile.rows.to_pylist()
    moments = {
        moment: [row for row in rows if row["moment"] == moment] for moment in MOMENTS
    }
    return Output(
        items={
            key(measure, moment): measure_item(found, measure, moment, smile)
            for moment, found in moments.items()
            for measure in MEASURES
        },
        tables={NAME: smile.rows},
        figures=drawn(
            {
                f"{NAME}_{moment}": figure_of(found, moment)
                for moment, found in moments.items()
            }
        ),
    )


ITEMS = tuple(key(measure, moment) for moment in MOMENTS for measure in MEASURES)
FIGURES = tuple(f"{NAME}_{moment}" for moment in MOMENTS)
ANALYSIS = Analysis(NAME, ITEMS, (NAME,), FIGURES, compute)
