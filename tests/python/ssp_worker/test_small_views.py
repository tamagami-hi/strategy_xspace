import json
from dataclasses import replace

import pytest
from builders import (
    daily_view,
    day_row,
    fixed_market,
    session_dates,
    table_of,
    trade_row,
    trial_of,
    view_of,
    write_market,
    write_sweep,
    write_view,
)
from conftest import run_child, write_job

from ssp_worker.analyses import COMPARE_FULL, FULL, SWEEP_FULL, WALK_FORWARD_FULL
from ssp_worker.child import run
from ssp_worker.inputs import VIEW_DAILY
from ssp_worker.report import checked

P_VALUE = "permutation.p_value"
MEAN = "permutation.mean_daily_net_pnl"
TOO_FEW = "fewer than 2 kept days"
UNKNOWN_DAY = "a day of unknown P&L"
RATES = [{"effective_from": "2020-01-01", "rate_ppb": 65_000_000}]
ALONE = {"market": None, "capital": None}
HELD = {"market": fixed_market(), "capital": 10_000_000}
SMALL = {
    "a day won": [500_000],
    "a day lost": [-500_000],
    "a day with no trade": [0],
    "a week with no trade": [0] * 5,
}
SWEEP_SCOPE = {"subject_kind": "sweep", "subject_ids": ["sweep-1"]}
COMPARE_SCOPE = {"subject_kind": "compare", "subject_ids": ["run-0", "run-1"]}
DAYS = session_dates(4)


def analysed(folder, view, market=None, names=FULL) -> dict:
    write_view(folder, view)
    table = None
    if market:
        path = folder.parent / "market" / "NIFTY.parquet"
        write_market(path, market)
        table = {"name": "NIFTY", "path": str(path)}
    return run(folder, write_job(folder, analyses=names, market=table))


def small_view(nets, market, capital):
    start = market[-len(nets)]["date"] if market else DAYS[0]
    return daily_view(nets, start=start, capital=capital, rates=RATES)


def assert_whole(report: dict) -> None:
    assert report["failed"] == []
    assert report["status"] == "complete"
    assert [key for key, found in report["items"].items() if "error" in found] == []
    assert report["missing"] == {"figures": [], "tables": []}


@pytest.mark.parametrize("held", [ALONE, HELD], ids=["alone", "market and capital"])
@pytest.mark.parametrize("nets", SMALL.values(), ids=SMALL)
def test_every_analysis_of_a_small_view_finishes_and_the_report_is_whole(
    tmp_path, nets, held
):
    folder = tmp_path / "analysis"
    view = small_view(nets, held["market"], held["capital"])
    report = analysed(folder, view, held["market"])
    assert_whole(report)
    assert checked(folder)["status"] == "complete"
    manifest = json.loads((folder / "manifest.json").read_text())
    assert sorted(manifest["wall_seconds"]) == sorted(FULL)


def test_one_kept_day_leaves_the_p_value_unknown_with_a_plain_reason(tmp_path):
    view = daily_view([500_000])
    found = analysed(tmp_path / "analysis", view, names=("permutation",))["items"]
    assert "error" not in found[P_VALUE]
    assert (found[P_VALUE]["value"], found[P_VALUE]["n"]) == (None, 1)
    assert found[P_VALUE]["params"]["reason"] == TOO_FEW
    assert found[P_VALUE]["seed"] is None


def test_one_kept_day_keeps_its_mean_since_the_mean_is_known(tmp_path):
    view = daily_view([-250_000])
    found = analysed(tmp_path / "analysis", view, names=("permutation",))["items"]
    assert found[MEAN]["value"] == -250_000.0
    assert found[MEAN]["n"] == 1
    assert "reason" not in found[MEAN]["params"]


def test_one_kept_day_draws_no_null_distribution(tmp_path):
    folder = tmp_path / "analysis"
    report = analysed(folder, daily_view([500_000]), names=("permutation",))
    assert_whole(report)
    assert (report["tables"], report["figures"]) == ([], [])
    assert not (folder / "figures" / "permutation.json").exists()


def test_a_day_filtered_out_or_a_gap_leaves_the_one_kept_day_alone(tmp_path):
    rows = [
        day_row(DAYS[0], 100, status="filtered", kept=False, removed_by="vix"),
        day_row(DAYS[1], 700),
        day_row(DAYS[2], 0, status="no_data", kept=False),
    ]
    view = view_of(rows, [trade_row(DAYS[1], 700)])
    found = analysed(tmp_path / "analysis", view, names=("permutation",))["items"]
    assert "error" not in found[P_VALUE]
    assert (found[P_VALUE]["value"], found[P_VALUE]["n"]) == (None, 1)
    assert found[MEAN]["value"] == 700.0


def test_no_kept_day_says_why_on_both_items(tmp_path):
    view = view_of([day_row(DAYS[0], 5, status="filtered", kept=False)])
    report = analysed(tmp_path / "analysis", view, names=("permutation",))
    assert_whole(report)
    for key in (P_VALUE, MEAN):
        found = report["items"][key]
        assert (found["value"], found["n"]) == (None, 0)
        assert found["params"].get("reason") == TOO_FEW


def test_a_day_of_unknown_p_and_l_says_why_on_both_items(tmp_path):
    rows = [day_row(DAYS[0], 5), day_row(DAYS[1], None, net_pnl=None)]
    report = analysed(tmp_path / "analysis", view_of(rows), names=("permutation",))
    assert_whole(report)
    for key in (P_VALUE, MEAN):
        found = report["items"][key]
        assert (found["value"], found["n"]) == (None, 2)
        assert found["params"].get("reason") == UNKNOWN_DAY


def two_trials(first, second):
    return [trial_of(0, first, {"sl": 10}), trial_of(1, second, {"sl": 20})]


def walked(trained, tested):
    return [
        trial_of(0, trained, {"sl": 10}, is_oos=False, window=0, start=DAYS[0]),
        trial_of(1, tested, {"sl": 10}, is_oos=True, window=0, start=DAYS[1]),
    ]


def swept(tmp_path, trials, kind="grid"):
    folder = tmp_path / "analysis"
    return folder, write_sweep(folder, trials, tmp_path / "runs", kind)


@pytest.mark.parametrize(
    "first, second",
    [([500], [-300]), ([0], [0]), ([0] * 5, [0] * 5)],
    ids=["one day", "a day with no trade", "a week with no trade"],
)
def test_a_small_sweep_and_a_small_comparison_finish_whole(tmp_path, first, second):
    folder, sweep = swept(tmp_path, two_trials(first, second))
    job = write_job(folder, analyses=SWEEP_FULL, scope=SWEEP_SCOPE, sweep=sweep)
    assert_whole(run(folder, job))
    compare = {"runs": sweep["trials"]}
    job = write_job(folder, analyses=COMPARE_FULL, scope=COMPARE_SCOPE, compare=compare)
    assert_whole(run(folder, job))


@pytest.mark.parametrize(
    "trained, tested",
    [([500], [-300]), ([0], [0])],
    ids=["one day", "a day with no trade"],
)
def test_a_small_walk_forward_finishes_whole(tmp_path, trained, tested):
    folder, sweep = swept(tmp_path, walked(trained, tested), "walk_forward")
    job = write_job(folder, analyses=WALK_FORWARD_FULL, scope=SWEEP_SCOPE, sweep=sweep)
    assert_whole(run(folder, job))


def test_a_chosen_trial_with_no_known_day_leaves_its_window_incomplete(tmp_path):
    gap = day_row(DAYS[0], 0, status="axis_untrusted", kept=False)
    first, second = walked([0], [900])
    trials = [replace(first, daily=table_of([gap], VIEW_DAILY)), second]
    folder, sweep = swept(tmp_path, trials, "walk_forward")
    write_job(folder, analyses=WALK_FORWARD_FULL, scope=SWEEP_SCOPE, sweep=sweep)
    assert run_child(folder).returncode == 0
    report = json.loads((folder / "report.json").read_text())
    assert_whole(report)
    found = report["items"]["walk_forward.net_pnl"]
    assert found["value"] is None
    assert found["params"]["incomplete_windows"] == [0]
