import itertools
import math

import numpy as np
import pytest
from builders import (
    daily_view,
    day_row,
    gap_days,
    gap_row,
    fixed_market,
    fixed_series,
    session_dates,
    view_of,
)
from scipy.special import gammaln

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.breaks import binseg_breaks, compute, pelt_breaks
from ssp_worker.bocpd import (
    BURN_IN,
    Prior,
    causal_breaks,
    likeliest_run,
    prior_from,
    recent_change,
    run_length_posterior,
)
from ssp_worker.report import figure_spec

NETS = fixed_series()["daily_pnl"]
MARKET = fixed_market()
NONE = Seeded("1", np.random.default_rng(1))
PRIOR = Prior(0.3, 1.5, 2.0, 1.2)
HAZARD = 0.2
SHORT = np.array([0.1, -0.4, 1.3, 0.7, 2.2, 1.9, 2.4])


def evidence(values, prior):
    size = len(values)
    if size == 0:
        return 1.0
    mean = values.mean()
    kappa = prior.kappa + size
    alpha = prior.alpha + size / 2
    spread = ((values - mean) ** 2).sum()
    shift = prior.kappa * size * (mean - prior.mean) ** 2 / (2 * kappa)
    beta = prior.beta + spread / 2 + shift
    log_value = (
        gammaln(alpha)
        - gammaln(prior.alpha)
        + prior.alpha * math.log(prior.beta)
        - alpha * math.log(beta)
        + 0.5 * math.log(prior.kappa / kappa)
        - size / 2 * math.log(2 * math.pi)
    )
    return math.exp(log_value)


def enumerated_posterior(values, hazard, prior):
    size = len(values)
    joint = np.zeros(size + 1)
    for marks in itertools.product((0, 1), repeat=size):
        weight, start = 1.0, 0
        for place, changed in enumerate(marks):
            weight *= hazard if changed else 1 - hazard
            if changed:
                weight *= evidence(values[start : place + 1], prior)
                start = place + 1
        weight *= evidence(values[start:], prior)
        joint[size - start] += weight
    return joint / joint.sum()


@pytest.mark.parametrize("length", [1, 2, 4, 7])
def test_the_recursion_is_the_posterior_over_every_segmentation(length):
    found = run_length_posterior(SHORT[:length], HAZARD, PRIOR)[-1]
    expected = enumerated_posterior(SHORT[:length], HAZARD, PRIOR)
    assert found[: length + 1] == pytest.approx(expected, rel=1e-9)


def test_with_a_constant_hazard_the_chance_of_run_length_zero_is_the_hazard():
    posterior = run_length_posterior(SHORT, HAZARD, PRIOR)
    assert posterior[:, 0] == pytest.approx(np.full(len(SHORT), HAZARD), rel=1e-12)


def test_each_day_s_posterior_sums_to_one():
    posterior = run_length_posterior(SHORT, HAZARD, PRIOR)
    assert posterior.sum(axis=1) == pytest.approx(np.ones(len(SHORT)), rel=1e-12)


def test_a_shift_in_the_mean_is_seen_within_days_and_a_stable_series_is_not():
    rng = np.random.default_rng(4)
    stable = rng.normal(size=60)
    shifted = np.concatenate([stable[:40], rng.normal(size=20) + 6])
    calm = run_length_posterior(stable[20:], 1 / 60, Prior(0.0, 1.0, 1.0, 1.0))
    moved = run_length_posterior(shifted[20:], 1 / 60, Prior(0.0, 1.0, 1.0, 1.0))
    assert likeliest_run(calm)[-1] == 40
    assert recent_change(moved)[22] > 0.5
    assert likeliest_run(moved)[-1] == 20


def test_a_day_s_posterior_is_unchanged_when_later_days_are_deleted():
    values = np.array(NETS, dtype=float)
    whole = causal_breaks(values)
    for cut in (25, 40, 60):
        shorter = causal_breaks(values[:cut])
        size = cut - BURN_IN
        assert shorter == pytest.approx(whole[:size, : size + 1], rel=1e-9)


def test_the_prior_is_set_from_the_burn_in_alone():
    values = np.array(NETS, dtype=float)
    prior = prior_from(values[:BURN_IN])
    assert prior.mean == pytest.approx(values[:BURN_IN].mean())
    assert prior.beta == pytest.approx(values[:BURN_IN].var(ddof=1))
    assert prior_from(np.zeros(BURN_IN)) is None


def best_partition(values, penalty, smallest):
    size = len(values)

    def cost(start, stop):
        part = values[start:stop]
        return ((part - part.mean()) ** 2).sum()

    best = {0: (0.0, [])}
    for stop in range(smallest, size + 1):
        options = []
        for start in best:
            if stop - start >= smallest:
                total = best[start][0] + cost(start, stop) + penalty
                options.append((total, best[start][1] + [stop]))
        if options:
            best[stop] = min(options, key=lambda option: option[0])
    return [end for end in best[size][1] if end < size]


def step_series():
    rng = np.random.default_rng(5)
    levels = np.repeat([0.0, 8.0, 2.0], 30)
    return levels + rng.normal(size=90)


def test_pelt_finds_the_optimal_partition_worked_by_dynamic_programming():
    values = step_series()
    penalty = 2 * values.var(ddof=1) * math.log(len(values))
    assert pelt_breaks(values) == best_partition(values, penalty, 5)
    assert pelt_breaks(values) == pytest.approx([30, 60], abs=2)


def test_binary_segmentation_finds_the_same_steps():
    assert binseg_breaks(step_series()) == pytest.approx([30, 60], abs=2)


def test_a_hindsight_item_says_what_it_is_and_names_its_dates():
    series = (step_series() * 1000).round().tolist()
    found = compute(daily_view(series), NONE, {}).items["breaks.pelt"]
    when = session_dates(len(series))
    assert found["value"] == 2
    assert (
        found["params"]["breaks"][0]
        == when[pelt_breaks(np.array(series))[0]].isoformat()
    )
    assert found["params"]["reading"].startswith("hindsight")
    assert found["method"].endswith("hindsight")


def test_the_bocpd_item_names_its_prior_and_its_chance_of_a_recent_break():
    view = daily_view(NETS, market=MARKET, start=MARKET[-len(NETS)]["date"])
    items = compute(view, NONE, {}).items
    found = items["breaks.bocpd.pnl"]
    assert found["n"] == len(NETS)
    assert found["params"]["expected_run_sessions"] == 60
    assert 0 <= found["params"]["chance_of_a_break_within_5"] <= 1
    assert "causal" in found["method"]
    assert items["breaks.bocpd.underlying"]["value"] is not None


def test_the_table_starts_after_the_burn_in_and_the_figures_validate():
    output = compute(daily_view(NETS), NONE, {})
    rows = output.tables["breaks_bocpd"].to_pylist()
    assert len(rows) == len(NETS) - BURN_IN
    assert rows[0]["date"] == session_dates(len(NETS))[BURN_IN]
    spec = figure_spec(output.figures["breaks_run_length"])
    assert spec["data"][0]["type"] == "heatmap"
    figure_spec(output.figures["breaks_equity"])


def test_a_long_run_length_is_cut_at_the_heatmap_s_height():
    nets = (np.arange(200) % 7 * 100.0 - 300).tolist()
    spec = figure_spec(compute(daily_view(nets), NONE, {}).figures["breaks_run_length"])
    assert len(spec["data"][0]["z"]) == 120


def test_without_a_market_table_the_underlying_needs_one():
    found = compute(daily_view(NETS), NONE, {}).items["breaks.bocpd.underlying"]
    assert found["needs"] == "market table"


def test_a_series_no_longer_than_the_burn_in_has_no_bocpd_but_keeps_hindsight():
    items = compute(daily_view(NETS[:15]), NONE, {}).items
    assert items["breaks.bocpd.pnl"]["value"] is None
    assert (
        items["breaks.bocpd.pnl"]["params"]["reason"] == "no more than 20 observations"
    )
    assert items["breaks.pelt"]["value"] is not None


def test_a_flat_burn_in_has_no_prior_and_says_so():
    nets = [0] * BURN_IN + NETS
    found = compute(daily_view(nets), NONE, {}).items["breaks.bocpd.pnl"]
    assert found["params"]["reason"] == "the first 20 observations do not vary"


NEED_P_AND_L = ("breaks.bocpd.pnl", "breaks.pelt", "breaks.binseg")
UNDERLYING = "breaks.bocpd.underlying"


def last_days(count):
    return session_dates(count, MARKET[-count]["date"])


def days_ending_unknown(market=MARKET):
    when = last_days(30)
    rows = [gap_row(day) for day in gap_days(MARKET[0]["date"], when[0])]
    rows += [day_row(day, 100 + index) for index, day in enumerate(when[:-1])]
    return view_of(rows + [day_row(when[-1], None, net_pnl=None)], market=market)


def whole_days(nets):
    start, held = last_days(len(nets))[0], MARKET[0]["date"]
    return daily_view(nets, market=MARKET, start=start, held_from=held)


@pytest.mark.parametrize(
    ("nets", "reason"),
    [([1, 2, 3], "fewer than 11 days: 3"), ([0] * 40, "the days do not vary")],
)
def test_too_little_p_and_l_is_null_and_says_which(nets, reason):
    output = compute(daily_view(nets), NONE, {})
    for key in NEED_P_AND_L:
        assert output.items[key]["value"] is None
        assert output.items[key]["params"]["reason"] == reason
    assert output.tables == {} and output.figures == {}


def test_an_unknown_day_leaves_every_p_and_l_item_null():
    output = compute(days_ending_unknown(), NONE, {})
    for key in NEED_P_AND_L:
        assert output.items[key]["value"] is None
        assert output.items[key]["n"] == 30
        assert output.items[key]["params"]["reason"] == "a day of unknown P&L"
    assert output.tables == {} and output.figures == {}


@pytest.mark.parametrize(
    "view",
    [days_ending_unknown(), whole_days([1, 2, 3]), whole_days([0] * 40)],
    ids=["an unknown day", "three days", "flat days"],
)
def test_the_underlying_s_breaks_need_no_p_and_l(view):
    found = compute(view, NONE, {}).items[UNDERLYING]
    assert found["value"] is not None
    assert found == compute(whole_days(NETS), NONE, {}).items[UNDERLYING]


def test_an_unknown_day_with_no_market_table_still_says_the_underlying_needs_one():
    found = compute(days_ending_unknown(None), NONE, {}).items[UNDERLYING]
    assert (found["value"], found.get("needs")) == (None, "market table")


def test_an_unknown_item_keeps_the_method_and_unit_it_has_when_known():
    known = compute(whole_days(NETS), NONE, {}).items
    unknown = compute(days_ending_unknown(), NONE, {}).items
    for key in NEED_P_AND_L:
        assert known[key]["value"] is not None
        assert unknown[key]["method"] == known[key]["method"]
        assert unknown[key]["unit"] == known[key]["unit"]
    assert unknown["breaks.pelt"]["params"]["reading"].startswith("hindsight")
