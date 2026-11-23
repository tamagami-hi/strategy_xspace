import re
from dataclasses import replace
from datetime import date, datetime, timedelta, timezone
from pathlib import Path

import numpy as np
import pyarrow as pa
import pytest
from builders import daily_view, day_row, view_of

from ssp_worker.analyses import ANALYSES, FULL
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.margin import (
    ABOVE_CAPITAL,
    ANNUALISED,
    DAILY_RETURN,
    DAYS,
    DRAWDOWN,
    FIGURES,
    FILES,
    HELD,
    ITEMS,
    LABEL,
    MEAN,
    NAME,
    PEAK,
    PLAIN,
    RETURN,
    STACK,
    UNKNOWN,
    compute,
)
from ssp_worker.inputs import InputRefused, Margin
from ssp_worker.job_record import analyses_of
from ssp_worker.margin_inputs import MARGIN_ROWS
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
IST = timezone(timedelta(hours=5, minutes=30))
FIRST_DAY, SECOND_DAY = date(2026, 11, 4), date(2026, 11, 5)
REASONS = Path(__file__).resolve().parents[4] / "crates/ssp-core/src/margin/unknown.rs"
FILE = "nsccl.20261104.i1"
RECORD = {
    "view": "base",
    "underlying": "NIFTY",
    "exchange": "NSE",
    "days_held": 2,
    "days_unknown": 0,
    "files": [
        {"file": "F_AEL_OPT_CONTRACTS_04112026.csv", "sha256": "ab", "days": 1},
        {"file": FILE, "sha256": None, "days": 2},
    ],
    "decisions": ["ANA-14", "ANA-15", "ANA-16", "ANA-17", "ANA-18"],
    "open_questions": ["Q-65", "Q-66", "Q-67", "Q-68", "Q-69", "Q-70"],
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


def of(view, rows, **record):
    schema = pa.schema(list(MARGIN_ROWS))
    table = pa.Table.from_pylist(list(rows), schema=schema)
    return replace(view, margin=Margin(table, RECORD | record))


def viewed(rows, nets=NETS, capital=16_000_000, kept=2, sessions=250.0, **record):
    view = daily_view(list(nets), start=FIRST_DAY, capital=capital, sessions=sessions)
    view = replace(view, record=view.record | {"kept_days": kept})
    return of(view, rows, **record)


def computed(rows=(FIRST, SECOND), **changed):
    return compute(viewed(rows, **changed), NONE, {})


def reading(found):
    return found["params"].get("reading")


def test_it_is_asked_for_and_never_part_of_a_full_analysis():
    assert NAME in ANALYSES
    assert NAME not in FULL
    assert analyses_of({"kind": NAME}, None) == [NAME]


def test_the_figures_by_hand():
    items = computed().items
    assert sorted(items) == sorted(ITEMS)
    assert items[PEAK]["value"] == 165_000.0
    assert items[MEAN]["value"] == 158_712.5
    assert items[RETURN]["value"] == pytest.approx(90_000 / 16_500_000)
    assert items[ANNUALISED]["value"] == pytest.approx(90_000 / 16_500_000 * 250 / 3)
    assert items[DAILY_RETURN]["value"] == pytest.approx(
        (150_000 / 15_242_500 - 60_000 / 16_500_000) / 2
    )
    assert items[DRAWDOWN]["value"] == pytest.approx(60_000 / 16_500_000)
    assert items[ABOVE_CAPITAL]["value"] == 1
    assert (items[HELD]["value"], items[UNKNOWN]["value"]) == (2, 0)
    assert {name: found["n"] for name, found in items.items()} == dict.fromkeys(
        ITEMS, 2
    )
    units = {name: found["unit"] for name, found in items.items()}
    money = {name for name, unit in units.items() if unit == "₹"}
    assert money == {PEAK, MEAN}
    days = {name for name, unit in units.items() if unit == "days"}
    assert days == {ABOVE_CAPITAL, HELD, UNKNOWN}
    assert set(units.values()) == {"₹", "days", "ratio"}


def test_every_figure_carries_the_label_and_the_answers_it_stands_on():
    items = computed().items
    for name in FIGURES:
        params = items[name]["params"]
        assert params["label"] == LABEL
        assert params["decisions"] == RECORD["decisions"]
        assert params["open_questions"] == RECORD["open_questions"]
        assert params["not_modelled"] == RECORD["not_modelled"]
    assert LABEL == "exchange margin, latest published parameters, no broker add-ons"


def test_the_peak_says_its_day_and_its_moment_in_indian_time():
    assert reading(computed().items[PEAK]) == "reached on 2026-11-05 at 11:06:00"
    earlier = computed([SECOND | {"date": FIRST_DAY}, FIRST | {"date": SECOND_DAY}])
    assert reading(earlier.items[PEAK]).startswith("reached on 2026-11-04")


def test_a_day_above_the_capital_is_one_past_it_and_not_at_it():
    assert computed(capital=16_500_000).items[ABOVE_CAPITAL]["value"] == 0
    assert computed(capital=16_499_999).items[ABOVE_CAPITAL]["value"] == 1
    assert computed(capital=15_242_499).items[ABOVE_CAPITAL]["value"] == 2


def test_with_no_capital_only_the_days_above_it_are_unknown():
    items = computed(capital=None).items
    assert items[ABOVE_CAPITAL]["value"] is None
    assert items[ABOVE_CAPITAL]["needs"] == "capital"
    unknown = [name for name in ITEMS if items[name]["value"] is None]
    assert unknown == [ABOVE_CAPITAL]


def test_with_no_sessions_per_year_only_the_annualised_return_is_unknown():
    items = computed(sessions=None).items
    unknown = [name for name in ITEMS if items[name]["value"] is None]
    assert unknown == [ANNUALISED]
    assert items[ANNUALISED]["params"]["reason"] == "the run has no sessions per year"


def test_one_unknown_day_leaves_every_figure_null_and_says_the_reason_once():
    out = computed([FIRST, UNREAD])
    for name in FIGURES:
        assert out.items[name]["value"] is None, name
        assert out.items[name]["needs"] == "every held day's margin", name
        assert out.items[name]["n"] == 1, name
        assert reading(out.items[name]) is None, name
    assert (out.items[HELD]["value"], out.items[UNKNOWN]["value"]) == (2, 1)
    assert reading(out.items[UNKNOWN]) == "1 with no SPAN file in force"
    assert out.items[UNKNOWN]["params"]["days_by_reason"] == {"no_file": 1}


def test_an_unknown_day_keeps_the_known_day_s_row_and_bar():
    out = computed([UNREAD, FIRST])
    rows = out.tables[DAYS].to_pylist()
    assert [row["date"] for row in rows] == [FIRST_DAY, SECOND_DAY]
    assert rows[0]["margin"] == 15_242_500
    assert (rows[1]["margin"], rows[1]["peak_ts"]) == (None, None)
    assert rows[1]["premium"] == 500_000
    assert rows[1]["note"] == "unknown: no SPAN file was in force for NIFTY"
    spec = figure_spec(out.figures[STACK])
    assert [bar["x"] for bar in spec["data"]] == [["2026-11-04"]] * 3
    note = spec["layout"]["title"]["subtitle"]["text"]
    assert note.endswith("1 of the 2 held days are unknown, not drawn.")


def test_a_bse_index_says_the_one_reason_once_and_draws_nothing():
    unread = UNREAD | {"unknown_detail": "no SPAN file was in force for SENSEX"}
    rows = [unread, unread | {"date": FIRST_DAY}]
    out = computed(rows, underlying="SENSEX", exchange="BSE", files=[])
    assert reading(out.items[UNKNOWN]) == (
        "2 with no SPAN file in force: SENSEX is a BSE index, "
        "whose clearing corporation's files are not stored"
    )
    said = [reading(out.items[name]) for name in ITEMS if name != UNKNOWN]
    assert said == [None] * (len(ITEMS) - 1)
    assert out.figures == {}
    assert out.tables[DAYS].num_rows == 2
    assert out.tables[FILES].num_rows == 0


def test_a_day_with_two_reasons_counts_under_each():
    both = UNREAD | {"unknown_reason": "contract_missing, no_elm"}
    found = computed([FIRST, both]).items[UNKNOWN]
    assert found["value"] == 1
    assert reading(found) == (
        "1 with a held contract that is not in its file, 1 with no exposure margin rate"
    )


def test_every_reason_the_engine_writes_is_said_in_words():
    codes = re.findall(r'=> "([a-z_]+)"', REASONS.read_text())
    assert len(codes) == 8
    assert sorted(codes) == sorted(PLAIN)
    for code in codes:
        found = computed([FIRST, UNREAD | {"unknown_reason": code}]).items[UNKNOWN]
        assert "_" not in reading(found)


def test_an_unknown_net_day_leaves_the_returns_null_and_keeps_the_margin():
    dates = [FIRST_DAY, SECOND_DAY]
    rows = [day_row(dates[0], 150_000), day_row(dates[1], -60_000, net_pnl=None)]
    out = compute(of(view_of(rows, capital=16_000_000), [FIRST, SECOND]), NONE, {})
    for name in (RETURN, ANNUALISED, DAILY_RETURN, DRAWDOWN):
        assert out.items[name]["value"] is None, name
        assert out.items[name]["needs"] == "every day's net P&L", name
    assert out.items[PEAK]["value"] == 165_000.0
    assert out.items[ABOVE_CAPITAL]["value"] == 1
    assert out.tables[DAYS].to_pylist()[1]["net_pnl"] is None


def test_a_day_held_across_a_gap_has_a_margin_and_no_daily_return():
    gap = day_row(SECOND_DAY, 0, status="no_data", net_pnl=None, gross_pnl=None)
    view = view_of([day_row(FIRST_DAY, 150_000), gap], capital=16_000_000)
    items = compute(of(view, [FIRST, SECOND]), NONE, {}).items
    assert items[PEAK]["value"] == 165_000.0
    assert items[DAILY_RETURN]["value"] is None
    assert items[DAILY_RETURN]["needs"] == "every day's net P&L"
    assert items[RETURN]["value"] == pytest.approx(150_000 / 16_500_000)


def test_a_day_that_blocked_nothing_is_no_division_by_zero():
    nothing = {"span": 0, "elm": 0, "premium": 0, "m_t": 0}
    items = computed([FIRST, SECOND | nothing]).items
    assert items[DAILY_RETURN]["value"] is None
    said = "no margin was blocked on a held day"
    assert items[DAILY_RETURN]["params"]["reason"] == said
    assert items[RETURN]["value"] == pytest.approx(90_000 / 15_242_500)
    none = computed([FIRST | nothing, SECOND | nothing]).items
    for name in (RETURN, ANNUALISED, DRAWDOWN):
        assert none[name]["value"] is None
        assert none[name]["params"]["reason"] == said
    assert (none[PEAK]["value"], none[MEAN]["value"]) == (0.0, 0.0)


def test_a_view_that_held_nothing_says_so():
    out = computed([])
    for name in FIGURES:
        assert (out.items[name]["value"], out.items[name]["n"]) == (None, 0)
        said = out.items[name]["params"]["reason"]
        assert said == "the book held nothing on a kept day"
    assert (out.items[HELD]["value"], out.items[UNKNOWN]["value"]) == (0, 0)
    assert reading(out.items[UNKNOWN]) is None
    assert out.figures == {}
    assert out.tables[DAYS].num_rows == 0


def test_the_stand_in_and_the_floor_are_said_on_the_day_and_in_the_items():
    row = FIRST | {"prior_eod": True, "excludes": "delivery_margin"}
    out = computed([row, SECOND], kept=3)
    stood_in = (
        "the previous session's end-of-day file stood in until the day's first file"
    )
    notes = [row["note"] for row in out.tables[DAYS].to_pylist()]
    assert notes == [f"{stood_in}; a floor: the delivery margin is not in it", ""]
    held = reading(out.items[HELD])
    assert held.startswith("2 of the view's 3 kept days held a position")
    assert held.endswith(f"on 1 of them {stood_in}")
    assert reading(out.items[PEAK]) == (
        "reached on 2026-11-05 at 11:06:00; "
        "a floor on 1 of the days, which leave out delivery margin"
    )


def test_the_days_table_holds_paise_the_moment_and_the_files():
    out = computed()
    rows = out.tables[DAYS].to_pylist()
    assert rows[0] == {
        "date": FIRST_DAY,
        "span": 9_002_500,
        "elm": 6_240_000,
        "premium": 0,
        "margin": 15_242_500,
        "peak_ts": at(FIRST_DAY, 14, 5),
        "net_pnl": 150_000,
        "files": f"{FILE}, nsccl.20261104.i2",
        "note": "",
    }
    assert out.tables[FILES].to_pylist() == RECORD["files"]


def test_the_bar_stacks_the_three_parts_in_rupees_with_the_label_in_words():
    spec = figure_spec(computed().figures[STACK])
    assert spec["layout"]["barmode"] == "stack"
    bars = {bar["name"]: bar for bar in spec["data"]}
    assert list(bars) == ["SPAN", "Exposure (ELM)", "Premium payable"]
    assert bars["SPAN"]["y"] == [90_025.0, 100_000.0]
    assert bars["Exposure (ELM)"]["y"] == [62_400.0, 60_000.0]
    assert bars["Premium payable"]["y"] == [0.0, 5_000.0]
    assert bars["SPAN"]["x"] == ["2026-11-04", "2026-11-05"]
    layout = spec["layout"]
    assert layout["xaxis"]["title"]["text"] == "session"
    assert layout["yaxis"]["title"]["text"] == "₹"
    assert layout["title"]["subtitle"]["text"] == (
        "Exchange margin, latest published parameters, no broker add-ons. "
        "Not in it: delivery margin, ad hoc margin."
    )


def test_parts_that_do_not_add_refuse_the_job():
    with pytest.raises(InputRefused, match="parts add to 15242500, not the margin 1"):
        computed([FIRST | {"m_t": 1}, SECOND])


def test_a_view_with_no_margin_refuses_the_job():
    with pytest.raises(InputRefused, match="no margin was worked out"):
        compute(daily_view([100]), NONE, {})
