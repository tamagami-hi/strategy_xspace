import json
import shutil
from dataclasses import replace
from datetime import date, datetime

import numpy as np
import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from builders import daily_view, day_row, view_of
from conftest import RESULTS, write_job

from ssp_worker.analyses import ANALYSES, FULL
from ssp_worker.analyses.attribution import (
    BOOK,
    COVERAGE,
    DAYS,
    HELD_FIGURES,
    ITEMS,
    NAME,
    RESIDUAL_SHARE,
    STACK,
    compute,
)
from ssp_worker.analyses.base import Seeded
from ssp_worker.attribution_inputs import ATTRIBUTION, BOOK_ROW, read_attributed
from ssp_worker.child import run
from ssp_worker.inputs import Attribution, InputRefused
from ssp_worker.job_record import analyses_of
from ssp_worker.market_hours import IST
from ssp_worker.report import figure_spec

NONE = Seeded("1", np.random.default_rng(1))
RECORD = {
    "view": "base",
    "step_seconds": 300,
    "convention": "sticky_strike",
    "time_basis": "calendar",
    "days_held": 2,
    "days_read": 2,
    "days_unknown": 0,
    "risk_free_rates": [
        {"id": 7, "effective_from": "2026-01-01", "rate_ppb": 52_500_000}
    ],
    "ssp_core_version": "0.1.0",
}
FIRST = {
    "date": date(2026, 10, 26),
    "gross_pnl": -10_000,
    "delta": -6_000,
    "gamma": -5_000,
    "theta": 3_000,
    "vega": -1_000,
    "execution": -500,
    "residual": -500,
    "unread": -100,
    "pct_slippage": 200,
    "charges": 300,
    "net_pnl": -10_500,
    "reads": 90,
    "reads_unknown": 10,
    "longest_step_seconds": 600,
    "risk_free_rate_id": 7,
    "unknown": None,
}
SECOND = FIRST | {
    "date": date(2026, 10, 27),
    "gross_pnl": 20_000,
    "delta": 15_000,
    "gamma": 1_000,
    "theta": 4_000,
    "vega": 0,
    "execution": -1_000,
    "residual": 1_000,
    "unread": 0,
    "net_pnl": 19_500,
    "reads": 100,
    "reads_unknown": 0,
}
UNKNOWN = FIRST | {
    "date": date(2026, 10, 28),
    "delta": None,
    "gamma": None,
    "theta": None,
    "vega": None,
    "execution": None,
    "residual": None,
    "unread": None,
    "reads": 0,
    "reads_unknown": 0,
    "risk_free_rate_id": None,
    "unknown": "no_risk_free_rate",
}
HELD = {
    "ts": 1_793_245_500_000,
    "date": date(2026, 10, 26),
    "kind": "fill",
    "fill_id": 1,
    "open_legs": 2,
    "unknown_legs": 0,
    "delta": -10.0,
    "gamma": -0.02,
    "theta": 1_000.0,
    "vega": -500.0,
    "forward_paise": 2_500_000.0,
}


def table_of(rows, columns):
    names = [name for name, _ in columns]
    arrays = [pa.array([row[name] for row in rows], kind) for name, kind in columns]
    return pa.Table.from_arrays(arrays, names=names)


def viewed(days, book=(HELD,), percentage=5_000_000, kept=None):
    held = Attribution(
        table_of(list(days), ATTRIBUTION), table_of(list(book), BOOK_ROW), RECORD
    )
    view = daily_view([100])
    settings = view.record["settings"] | {"slippage_pct_ppb": percentage}
    record = {"settings": settings, "kept_days": len(days) if kept is None else kept}
    return replace(view, attribution=held, record=view.record | record)


def test_it_is_asked_for_and_never_part_of_a_full_analysis():
    assert NAME in ANALYSES
    assert NAME not in FULL
    assert analyses_of({"kind": NAME}, None) == [NAME, "holding"]


def test_totals_are_rupees_by_hand_and_name_the_convention_and_the_row():
    out = compute(viewed([FIRST, SECOND]), NONE, {})
    assert sorted(out.items) == sorted(ITEMS)
    assert out.items["attribution.delta"]["value"] == 90.0
    assert out.items["attribution.gamma"]["value"] == -40.0
    assert out.items["attribution.theta"]["value"] == 70.0
    assert out.items["attribution.vega"]["value"] == -10.0
    assert out.items["attribution.execution"]["value"] == -15.0
    assert out.items["attribution.residual"]["value"] == 5.0
    assert out.items["attribution.unread"]["value"] == -1.0
    assert out.items["attribution.charges"]["value"] == 6.0
    assert out.items["attribution.net_pnl"]["value"] == 90.0
    assert out.items["attribution.delta"]["n"] == 2
    params = out.items["attribution.delta"]["params"]
    assert params["convention"] == "sticky_strike"
    assert params["time_basis"] == "calendar"
    assert params["risk_free_rates"][0]["id"] == 7


def test_the_residual_share_and_the_coverage_by_hand():
    out = compute(viewed([FIRST, SECOND]), NONE, {})
    assert out.items[RESIDUAL_SHARE]["value"] == pytest.approx(1_500 / 30_000)
    assert out.items[COVERAGE]["value"] == pytest.approx(190 / 200)
    assert out.items[COVERAGE]["n"] == 200


def test_a_row_that_breaks_the_identity_refuses_the_job():
    broken = FIRST | {"residual": -499}
    with pytest.raises(InputRefused, match="parts add to -9999"):
        compute(viewed([broken]), NONE, {})


def test_an_unknown_day_leaves_the_total_null_and_says_why():
    out = compute(viewed([FIRST, UNKNOWN]), NONE, {})
    found = out.items["attribution.delta"]
    assert found["value"] is None
    assert found["n"] == 1
    assert found["params"]["reason"] == "1 days are unknown"
    assert found["params"]["unknown_days"] == {"no_risk_free_rate": 1}
    assert out.items["attribution.charges"]["value"] == 6.0
    assert out.items[RESIDUAL_SHARE]["value"] == pytest.approx(500 / 10_000)


def test_no_percentage_set_says_so_and_never_that_days_are_unknown():
    unset = {"pct_slippage": None}
    out = compute(viewed([FIRST | unset, SECOND | unset], percentage=None), NONE, {})
    found = out.items["attribution.pct_slippage"]
    assert found["value"] is None
    assert found["n"] == 0
    assert found["params"]["reason"] == "the view sets no slippage percentage"
    assert out.items["attribution.net_pnl"]["value"] == 90.0


def test_a_percentage_set_with_a_day_unread_still_says_the_day_is_unknown():
    unread = SECOND | {"pct_slippage": None}
    found = compute(viewed([FIRST, unread]), NONE, {}).items["attribution.pct_slippage"]
    assert found["value"] is None
    assert found["n"] == 1
    assert found["params"]["reason"] == "1 days are unknown"


def test_the_basis_says_plainly_when_a_kept_day_held_nothing():
    out = compute(viewed([FIRST, SECOND], kept=3), NONE, {})
    found = out.items["attribution.delta"]
    assert found["n"] == 2
    assert found["params"].get("reading") == (
        "2 of the view's 3 kept days held a position; "
        "a day that held nothing has no row"
    )


def test_every_kept_day_held_adds_no_reading():
    out = compute(viewed([FIRST, SECOND]), NONE, {})
    assert "reading" not in out.items["attribution.delta"]["params"]


def test_a_view_with_no_rows_reads_null_and_says_why():
    out = compute(viewed([], []), NONE, {})
    found = out.items["attribution.delta"]
    assert found["value"] is None
    assert found["params"]["reason"] == "the book held nothing on a kept day"
    assert out.items[RESIDUAL_SHARE]["value"] is None
    assert out.items[COVERAGE]["value"] is None


def test_the_stack_shows_the_residual_and_stands_on_the_net():
    out = compute(viewed([FIRST, UNKNOWN]), NONE, {})
    spec = figure_spec(out.figures[STACK])
    names = [trace["name"] for trace in spec["data"]]
    assert names[:6] == [
        "time decay",
        "direction",
        "movement",
        "volatility",
        "prices filled at",
        "not explained",
    ]
    assert "charges" in names
    assert names[-1] == "net profit"
    assert spec["layout"]["barmode"] == "relative"
    assert "annotations" not in spec["layout"]
    note = spec["layout"]["title"]["subtitle"]["text"]
    assert "spread paid" in note
    residual = next(trace for trace in spec["data"] if trace["name"] == "not explained")
    assert residual["y"][0] == -5.0
    assert residual["y"][1] is None


def test_what_was_held_is_drawn_apart_each_with_its_own_unit_and_the_clock_s_time():
    out = compute(viewed([FIRST]), NONE, {})
    specs = {name: figure_spec(out.figures[name]) for name in HELD_FIGURES}
    assert [len(spec["data"]) for spec in specs.values()] == [1, 1, 1, 1]
    units = {
        name: spec["layout"]["yaxis"]["title"]["text"] for name, spec in specs.items()
    }
    assert units == {
        "attribution_held_theta": "₹ for each calendar day",
        "attribution_held_delta": "₹ of the underlying",
        "attribution_held_gamma": "₹ for a 1% move",
        "attribution_held_vega": "₹ for each point of volatility",
    }
    direction = specs["attribution_held_delta"]["data"][0]
    assert direction["y"][0] == pytest.approx(-10 * 25_000)
    want = 0.5 * -0.02 * (0.01 * 25_000) ** 2
    movement = specs["attribution_held_gamma"]["data"][0]
    assert movement["y"][0] == pytest.approx(want)
    moment = datetime.fromtimestamp(HELD["ts"] / 1000, IST)
    assert direction["x"][0] == moment.strftime("%Y-%m-%d %H:%M:%S")


def test_a_part_no_day_knows_is_not_drawn():
    rows = [day | {"pct_slippage": None} for day in (FIRST, UNKNOWN)]
    spec = figure_spec(compute(viewed(rows), NONE, {}).figures[STACK])
    names = [trace["name"] for trace in spec["data"]]
    assert "slippage percentage" not in names
    assert names[-2:] == ["charges", "net profit"]


def test_a_book_whose_greeks_are_all_unknown_draws_no_figure():
    blank = {name: None for name in ("delta", "gamma", "theta", "vega")}
    out = compute(viewed([FIRST], [HELD | blank]), NONE, {})
    assert set(out.figures) == {STACK}
    assert out.tables[BOOK].num_rows == 1


def test_each_day_names_its_source_seconds_or_minutes():
    days = [
        day_row(FIRST["date"], 100, data_source="store"),
        day_row(SECOND["date"], 100, data_source="candles"),
        day_row(UNKNOWN["date"], 100, data_source="candles"),
    ]
    view = replace(viewed([FIRST, SECOND, UNKNOWN]), daily=view_of(days).daily)
    out = compute(view, NONE, {})
    assert out.tables[DAYS].column("source").to_pylist() == [
        "seconds",
        "minutes",
        "minutes",
    ]
    params = out.items["attribution.delta"]["params"]
    assert params["sources"] == {"seconds": 1, "minutes": 2}


def on_one_day(data_source, minutes_iv):
    days = [day_row(FIRST["date"], 100, data_source=data_source)]
    view = replace(viewed([FIRST]), daily=view_of(days).daily)
    read = replace(view.attribution, minutes_iv=minutes_iv)
    out = compute(replace(view, attribution=read), NONE, {})
    return out.items["attribution.vega"]["params"]


def test_a_split_of_minutes_names_the_iv_its_reader_wrote_down():
    assert on_one_day("candles", "own")["minutes_iv"] == "own"


def test_a_split_of_minutes_whose_reader_wrote_none_down_names_none():
    params = on_one_day("candles", None)
    assert params["sources"] == {"minutes": 1}
    assert "minutes_iv" not in params


def test_a_split_of_seconds_alone_says_nothing_of_a_minute_s_iv():
    params = on_one_day("store", "own")
    assert params["sources"] == {"seconds": 1}
    assert "minutes_iv" not in params


def test_a_day_the_view_does_not_list_names_no_source():
    out = compute(viewed([FIRST]), NONE, {})
    assert out.tables[DAYS].column("source").to_pylist() == [None]
    assert "sources" not in out.items["attribution.delta"]["params"]


def test_the_tables_are_the_rows_rust_gave():
    out = compute(viewed([FIRST]), NONE, {})
    assert out.tables[DAYS].num_rows == 1
    assert out.tables[BOOK].num_rows == 1


def test_the_files_ssp_core_writes_read_and_give_items():
    view = read_attributed(RESULTS / "run" / "analysis" / "base-attribution")
    assert view.attribution.record["convention"] == "sticky_strike"
    assert "view/attribution.parquet" in view.hashes
    assert "view/book.parquet" in view.hashes
    assert "view/attribution.json" in view.hashes
    out = compute(view, NONE, {})
    values = json.loads((RESULTS / "values.json").read_text())
    rows = values["run/analysis/base-attribution/view/attribution.parquet"]
    known = [row for row in rows if row["unknown"] is None]
    assert len(known) == len(rows) - 1
    found = out.items["attribution.delta"]
    assert (found["value"], found["n"]) == (None, len(known))
    charges = out.items["attribution.charges"]["value"]
    assert charges == sum(row["charges"] for row in rows) / 100
    share = sum(abs(row["residual"]) for row in known)
    share /= sum(abs(row["gross_pnl"]) for row in known)
    assert out.items[RESIDUAL_SHARE]["value"] == pytest.approx(share)


def test_a_view_kept_before_the_attribution_reads_as_it_did():
    view = read_attributed(RESULTS / "run" / "analysis" / "base")
    assert view.attribution is None
    with pytest.raises(InputRefused, match="no attribution.parquet"):
        compute(view, NONE, {})


def test_a_table_of_other_columns_is_refused(tmp_path):
    folder = tmp_path / "base-attribution"
    shutil.copytree(RESULTS / "run" / "analysis" / "base-attribution", folder)
    table = pa.table({"date": [date(2026, 10, 26)]})
    marked = table.replace_schema_metadata({"ssp_schema": "2"})
    pq.write_table(marked, folder / "view" / "attribution.parquet")
    with pytest.raises(InputRefused, match="columns are not ssp_schema 2"):
        read_attributed(folder)


def test_a_record_of_other_keys_is_refused(tmp_path):
    folder = tmp_path / "base-attribution"
    shutil.copytree(RESULTS / "run" / "analysis" / "base-attribution", folder)
    path = folder / "view" / "attribution.json"
    record = json.loads(path.read_text()) | {"extra": 1}
    path.write_text(json.dumps(record))
    with pytest.raises(InputRefused, match="extra"):
        read_attributed(folder)


def test_the_child_runs_it_over_the_folder_rust_wrote_and_twice_gives_the_same(
    tmp_path,
):
    folder = tmp_path / "base-attribution"
    shutil.copytree(RESULTS / "run" / "analysis" / "base-attribution", folder)
    job = write_job(folder, analyses=(NAME,), kind=NAME)
    report = run(folder, job)
    assert report["status"] == "complete"
    assert report["tables"] == sorted([DAYS, BOOK])
    assert report["figures"] == sorted([STACK, *HELD_FIGURES])
    found = report["items"]["attribution.delta"]
    assert found["value"] is None
    assert found["params"]["unknown_days"] == {"no_risk_free_rate": 1}
    manifest = json.loads((folder / "manifest.json").read_text())
    assert "view/book.parquet" in manifest["inputs"]
    first = (folder / "report.json").read_bytes()
    run(folder, job)
    assert (folder / "report.json").read_bytes() == first
