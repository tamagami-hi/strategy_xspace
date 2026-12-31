from dataclasses import replace

from test_attribution import FIRST, NONE, SECOND, UNKNOWN, viewed

from ssp_worker.analyses.attribution import DAYS, NAME, compute


def told_by(time_by, calendar_days=()):
    view = viewed([FIRST, SECOND, UNKNOWN])
    read = replace(
        view.attribution, time_by=time_by, calendar_days=frozenset(calendar_days)
    )
    return compute(replace(view, attribution=read), NONE, {})


def test_each_day_and_the_items_say_by_what_the_time_was_told():
    out = told_by("market_clock", [SECOND["date"]])
    told = out.tables[DAYS].column("time_by").to_pylist()
    assert told == ["market_clock", "calendar", None]
    theta, vega, delta = (
        out.items[f"{NAME}.{of}"] for of in ("theta", "vega", "delta")
    )
    assert theta["params"]["time_by"] == {"calendar": 1, "market_clock": 1}
    assert "market's clock" in theta["method"]
    assert "market's clock" in vega["method"]
    assert delta["method"].startswith("Σ s·q·Δ·ΔF")


def test_a_split_by_the_calendar_alone_keeps_the_calendar_s_method():
    out = told_by("calendar")
    theta = out.items[f"{NAME}.theta"]
    assert theta["params"]["time_by"] == {"calendar": 2}
    assert theta["method"] == "Σ s·q·Θ·days over each step, calendar time"


def test_a_split_made_before_names_no_clock():
    out = told_by(None)
    assert "time_by" not in out.items[f"{NAME}.theta"]["params"]
    assert out.tables[DAYS].column("time_by").to_pylist() == [None] * 3
