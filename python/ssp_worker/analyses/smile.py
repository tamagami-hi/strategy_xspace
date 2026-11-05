from collections import Counter

import numpy as np

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.lines import lines
from ssp_worker.inputs import InputRefused, Smile, View
from ssp_worker.report import explained, item

NAME = "smile"
MOMENTS = ("open", "entry", "close")
MEASURES = ("risk_reversal", "butterfly", "slope")
NEEDS_CHAIN = "index chain"
MISSING = "view/smile.parquet is missing: no market read ran for this analysis"
NO_KNOWN = "no row of this moment knows this measure"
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
TITLES = {
    "open": "The smile at the session's first captured second, by day",
    "entry": "The smile at the day's first entry, by day",
    "close": "The smile at the session's last captured second, by day",
}


def key(measure: str, moment: str) -> str:
    return f"{NAME}.{measure}_{moment}"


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
    said = explained(params, value, NO_KNOWN)
    return item(value, len(known), UNITS[measure], METHODS[measure], said)


def figure_of(rows: list[dict], moment: str):
    dates = [row["date"].isoformat() for row in rows]
    series = {measure: [row[measure] for row in rows] for measure in MEASURES}
    return lines(dates, series, TITLES[moment], "session", "annualised")


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    smile = view.smile
    if smile is None:
        raise InputRefused(MISSING)
    if not smile.record["has_chain"]:
        return Output(
            items={name: item(None, 0, "", NAME, needs=NEEDS_CHAIN) for name in ITEMS}
        )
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
        figures={
            f"{NAME}_{moment}": figure_of(found, moment)
            for moment, found in moments.items()
        },
    )


ITEMS = tuple(key(measure, moment) for moment in MOMENTS for measure in MEASURES)
FIGURES = tuple(f"{NAME}_{moment}" for moment in MOMENTS)
ANALYSIS = Analysis(NAME, ITEMS, (NAME,), FIGURES, compute)
