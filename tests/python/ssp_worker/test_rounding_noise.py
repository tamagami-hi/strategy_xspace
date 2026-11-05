import json

import numpy as np
import pytest
from builders import (
    daily_view,
    known_paths,
    known_pbo,
    trial_of,
    write_cscv,
    write_paths,
    write_sweep,
    write_validation,
    write_view,
)
from conftest import SEED, write_job

from ssp_worker.analyses import FULL, bootstrap
from ssp_worker.child import draws, run
from ssp_worker.figures.diagnostics import normal_histogram
from ssp_worker.figures.distribution import (
    interval_distribution,
    null_distribution,
    split_at_zero,
)
from ssp_worker.headline import frame_of, observed
from ssp_worker.report import checked, figure_spec

CAPITAL = 10_000_000
RATES = [{"effective_from": "2020-01-01", "rate_ppb": 65_000_000}]
LOSERS = {
    "losing more each day": [-100_000 - day for day in range(30)],
    "the same loss but one": [-100_000] * 29 + [-100_001],
}
REPS = 300
PARAMETERS = {"bootstrap": {"reps": REPS}}
SWEEP_SCOPE = {"subject_kind": "sweep", "subject_ids": ["sweep-1"]}
ULP = np.spacing(8.3)
TWO_ULPS = 8.3 + np.array([0, 1, 2] * 100) * ULP
FORTY_ULPS = 8.3 + np.arange(300) % 41 * ULP
DRAWN = {
    "an interval": lambda values: interval_distribution(
        values, 8.3, [8.3, 8.3], "t", "x"
    ),
    "a null": lambda values: null_distribution(values, 8.3, "t", "x"),
    "a split at zero": lambda values: split_at_zero(values, "t", "x", "n", "zero"),
    "a normal curve": lambda values: normal_histogram(values, "t", "x"),
}


def analysed(folder, view, names, **changed) -> dict:
    write_view(folder, view)
    return run(folder, write_job(folder, analyses=names, **changed))


def bars_of(folder, name) -> dict:
    path = folder / "figures" / f"{name}.json"
    assert path.is_file(), f"{name} was not drawn"
    return json.loads(path.read_text())["data"][0]


def filled(bars: dict) -> list:
    return [count for count in bars["y"] if count]


def trace_of(draw, values) -> dict | str:
    try:
        return figure_spec(draw(values))["data"][0]
    except ValueError as error:
        return str(error)


@pytest.mark.parametrize("capital", [None, CAPITAL], ids=["no capital", "capital"])
@pytest.mark.parametrize("nets", LOSERS.values(), ids=LOSERS)
def test_a_run_that_loses_every_day_gives_a_whole_report(tmp_path, nets, capital):
    folder = tmp_path / "analysis"
    view = daily_view(nets, capital=capital, rates=RATES)
    report = analysed(folder, view, FULL, parameters=PARAMETERS)
    assert report["failed"] == []
    assert report["status"] == "complete"
    assert checked(folder)["status"] == "complete"


@pytest.mark.parametrize("nets", LOSERS.values(), ids=LOSERS)
def test_resamples_the_same_up_to_rounding_draw_as_one_value(tmp_path, nets):
    folder = tmp_path / "analysis"
    report = analysed(folder, daily_view(nets), ("bootstrap",), parameters=PARAMETERS)
    bars = bars_of(folder, "bootstrap_calmar")
    assert filled(bars) == [REPS]
    place = bars["x"][int(np.argmax(bars["y"]))]
    value = report["items"]["bootstrap.calmar"]["value"]
    assert place == pytest.approx(value, abs=bars["width"])


def test_the_metric_s_own_interval_stays_as_it_is(tmp_path):
    view = daily_view(LOSERS["the same loss but one"])
    frame = frame_of(view)
    block = bootstrap.block_length(frame.net)
    drawn = bootstrap.replicates(frame, block, REPS, draws(int(SEED), "bootstrap"))
    expected = bootstrap.interval(
        drawn["calmar"],
        observed(frame)["calmar"],
        bootstrap.leave_one_out(frame)["calmar"],
    )[0]
    folder = tmp_path / "analysis"
    report = analysed(folder, view, ("bootstrap",), parameters=PARAMETERS)
    found = report["items"]["bootstrap.calmar"]
    assert found.get("ci") == expected
    assert found["ci"] is not None


def swept(tmp_path, sharpes, logits):
    folder = tmp_path / "analysis"
    trials = [trial_of(0, [1, 2]), trial_of(1, [3, 4])]
    listed = write_sweep(folder, trials, tmp_path / "runs")
    pbo = known_pbo(0.5, 2, len(logits))
    paths = {None: known_paths(float(sharpes[0]), 2, len(sharpes))}
    write_validation(folder, [(None, pbo)], paths)
    write_cscv(folder, [(0.5, 0.25, float(logit)) for logit in logits])
    write_paths(folder, [float(sharpe) for sharpe in sharpes])
    return folder, listed


@pytest.mark.parametrize(
    "name, figure",
    [("cpcv_paths", "cpcv_paths_histogram"), ("pbo", "pbo_logit_histogram")],
)
def test_a_sweep_s_stored_values_the_same_up_to_rounding_draw_as_one(
    tmp_path, name, figure
):
    folder, listed = swept(tmp_path, TWO_ULPS[:3], TWO_ULPS[:3])
    report = run(
        folder, write_job(folder, analyses=(name,), scope=SWEEP_SCOPE, sweep=listed)
    )
    assert report["failed"] == []
    assert filled(bars_of(folder, figure)) == [3]


@pytest.mark.parametrize("draw", DRAWN.values(), ids=DRAWN)
@pytest.mark.parametrize(
    "values", [TWO_ULPS, FORTY_ULPS], ids=["raises today", "draws bars of noise"]
)
def test_every_histogram_draws_rounding_noise_as_one_value(draw, values):
    bars = trace_of(draw, values)
    assert isinstance(bars, dict), bars
    assert filled(bars) == [len(values)]


@pytest.mark.parametrize("draw", DRAWN.values(), ids=DRAWN)
def test_two_kinds_of_noise_draw_the_same_counts(draw):
    first, second = trace_of(draw, TWO_ULPS), trace_of(draw, FORTY_ULPS)
    assert isinstance(first, dict), first
    assert first["y"] == second["y"]
    assert first["width"] == second["width"]


def test_noise_around_zero_draws_as_one_value():
    values = np.random.default_rng(1).random(300) * 1e-17
    bars = trace_of(DRAWN["a split at zero"], values)
    assert filled(bars) == [300]


def test_noise_on_a_large_sum_draws_as_one_value():
    values = 3e6 + np.arange(300) % 41 * np.spacing(3e6)
    assert filled(trace_of(DRAWN["an interval"], values)) == [300]


def test_a_paisa_on_a_crore_is_a_real_spread_not_rounding():
    values = 1e7 + np.arange(300) % 2 * 0.01
    assert filled(trace_of(DRAWN["an interval"], values)) == [150, 150]


def test_a_small_real_spread_near_zero_keeps_its_bars():
    values = np.arange(300) % 2 * 1e-11
    assert filled(trace_of(DRAWN["a split at zero"], values)) == [150, 150]


def test_nothing_to_draw_stays_an_empty_figure():
    bars = trace_of(DRAWN["a split at zero"], np.zeros(0))
    assert isinstance(bars, dict), bars
    assert filled(bars) == []


def test_values_exactly_equal_draw_as_they_always_did():
    values = np.full(10, 0.1234567890123456)
    expected = np.histogram(values, bins="auto")
    bars = trace_of(DRAWN["a split at zero"], values)
    assert bars["y"] == expected[0].tolist()
    assert bars["width"] == pytest.approx(1.0)
