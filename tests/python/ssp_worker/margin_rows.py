from dataclasses import replace
from datetime import date, datetime, timedelta, timezone

import numpy as np
import pyarrow as pa
from builders import daily_view

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.margin import compute
from ssp_worker.inputs import Margin
from ssp_worker.margin_inputs import MARGIN_ROWS

NONE = Seeded("1", np.random.default_rng(1))
IST = timezone(timedelta(hours=5, minutes=30))
FIRST_DAY, SECOND_DAY = date(2026, 11, 4), date(2026, 11, 5)
THIRD_DAY = date(2026, 11, 6)
FILE = "nsccl.20261104.i1"
RECORD = {
    "view": "base",
    "underlying": "NIFTY",
    "exchange": "NSE",
    "days_held": 2,
    "days_unknown": 0,
    "days_lost": 0,
    "files": [
        {
            "file": "F_AEL_OPT_CONTRACTS_04112026.csv",
            "sha256": "ab",
            "days": 1,
            "partial": False,
        },
        {"file": FILE, "sha256": None, "days": 2, "partial": True},
    ],
    "decisions": ["ANA-14", "ANA-15", "ANA-16", "ANA-17", "ANA-18", "ANA-27"],
    "not_modelled": ["delivery margin", "ad hoc margin"],
    "ssp_core_version": "0.1.0",
}


def at(day, hour, minute):
    moment = datetime(day.year, day.month, day.day, hour, minute, tzinfo=IST)
    return int(moment.timestamp() * 1000)


FIRST = {
    "date": FIRST_DAY,
    "span": 9_002_500,
    "elm": 6_240_000,
    "premium": 0,
    "m_t": 15_242_500,
    "peak_ts": at(FIRST_DAY, 14, 5),
    "files": f"{FILE}, nsccl.20261104.i2",
    "prior_eod": False,
    "partial": False,
    "carries_long_option": False,
    "excludes": None,
    "unknown_reason": None,
    "unknown_detail": None,
}
SECOND = FIRST | {
    "date": SECOND_DAY,
    "span": 10_000_000,
    "elm": 6_000_000,
    "premium": 500_000,
    "m_t": 16_500_000,
    "peak_ts": at(SECOND_DAY, 11, 6),
    "files": FILE,
}
UNREAD = SECOND | {
    "span": None,
    "elm": None,
    "m_t": None,
    "peak_ts": None,
    "files": "",
    "unknown_reason": "no_file",
    "unknown_detail": "no SPAN file was in force for NIFTY",
}
NETS = (150_000, -60_000, 0)


STORED = {"stored_from": "2026-09-01", "stored_to": "2026-11-27"}


def of(view, rows, stored=None, **record):
    schema = pa.schema(list(MARGIN_ROWS))
    table = pa.Table.from_pylist(list(rows), schema=schema)
    return replace(view, margin=Margin(table, RECORD | record, stored))


def viewed(
    rows, nets=NETS, capital=16_000_000, kept=2, sessions=250.0, stored=None, **record
):
    view = daily_view(list(nets), start=FIRST_DAY, capital=capital, sessions=sessions)
    view = replace(view, record=view.record | {"kept_days": kept})
    return of(view, rows, stored, **record)


def computed(rows=(FIRST, SECOND), **changed):
    return compute(viewed(rows, **changed), NONE, {})


def reading(found):
    return found["params"].get("reading")
