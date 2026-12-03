import math

import numpy as np
import pytest
from arch import arch_model
from builders import (
    daily_view,
    day_row,
    fixed_market,
    fixed_series,
    gap_days,
    gap_row,
    session_dates,
    view_of,
)

from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.conditioning import (
    compute,
    forecast_by_day,
    har_outputs,
    scaled_sizes,
)
from ssp_worker.report import figure_spec
from ssp_worker.series import market_of
from ssp_worker.volatility import (
    FEWEST_HAR,
    REFIT_SESSIONS,
    causal_terciles,
    expanding_mean_before,
    har_features,
    har_forecast,
)

NETS = fixed_series()["daily_pnl"]
MARKET = fixed_market()
NONE = Seeded("1", np.random.default_rng(1))
SESSIONS = 248.0
REALISED = np.array([row["realised_var_1s"] for row in MARKET])


def view_over(rows=MARKET, nets=NETS, offset=0):
    start = MARKET[len(MARKET) - offset - len(nets)]["date"]
    held = rows[0]["date"]
    return daily_view(nets, market=rows, start=start, held_from=held, sessions=SESSIONS)


def test_terciles_are_nearest_rank_of_the_days_before_and_unknown_below_twenty():
    history = np.arange(1.0, 22.0)
    values = np.concatenate([history, [7.0, 8.0, 14.0, 15.0]])
    labels = causal_terciles(values)
    assert labels[:20] == [None] * 20
    assert labels[21] == "low"
    assert labels[22] == "mid"
    assert labels[23] == "mid"
    assert labels[24] == "high"


def test_the_terciles_boundaries_are_the_ceil_third_smallest_of_those_before():
    values = np.array([float(n) for n in range(10, 30)] + [16.0, 17.0, 23.0, 24.0])
    count = 20
    assert math.ceil(count / 3) == 7 and math.ceil(2 * count / 3) == 14
    assert causal_terciles(values)[20:22] == ["low", "mid"]
    assert causal_terciles(np.array(values[:20].tolist() + [23.0]))[20] == "mid"
    assert causal_terciles(np.array(values[:20].tolist() + [24.0]))[20] == "high"


def test_at_twenty_one_days_the_lower_boundary_is_the_seventh_smallest():
    history = [float(n) for n in range(1, 22)]
    assert causal_terciles(np.array(history + [7.0]))[21] == "low"
    assert causal_terciles(np.array(history + [8.0]))[21] == "mid"


def test_an_unknown_value_has_no_label_and_counts_for_no_later_boundary():
    values = np.array([float(n) for n in range(20)] + [np.nan, 19.0])
    labels = causal_terciles(values)
    assert labels[20] is None
    assert labels[21] == "high"
    with_gap = np.array([np.nan] + [float(n) for n in range(19)] + [18.0])
    assert causal_terciles(with_gap)[20] is None


def test_a_label_does_not_change_when_later_days_are_deleted():
    rng = np.random.default_rng(1)
    values = rng.normal(size=80)
    whole = causal_terciles(values)
    for cut in (25, 40, 79):
        assert causal_terciles(values[:cut]) == whole[:cut]


def test_the_expanding_mean_is_of_the_days_before_only():
    values = np.arange(1.0, 23.0)
    found = expanding_mean_before(values)
    assert np.isnan(found[:20]).all()
    assert found[20] == pytest.approx(values[:20].mean())
    assert found[21] == pytest.approx(values[:21].mean())


def test_a_size_is_the_mean_forecast_before_the_day_over_the_day_s_forecast():
    forecasts = np.array([2.0] * 20 + [4.0, 1.0])
    sizes = scaled_sizes(forecasts)
    assert sizes[20] == pytest.approx(0.5)
    assert sizes[21] == pytest.approx((2.0 * 20 + 4.0) / 21)


def test_har_features_are_the_day_week_and_month_means_ending_on_the_day():
    features = har_features(REALISED)
    assert np.isnan(features[20]).all()
    place = 40
    assert features[place, 0] == REALISED[place]
    assert features[place, 1] == pytest.approx(REALISED[place - 4 : place + 1].mean())
    assert features[place, 2] == pytest.approx(REALISED[place - 21 : place + 1].mean())


def test_har_is_least_squares_on_what_was_known_before_each_window():
    features = har_features(REALISED)
    split = FEWEST_HAR
    rows = np.arange(21, split - 1)
    design = np.column_stack([np.ones(len(rows)), features[rows]])
    beta, *_ = np.linalg.lstsq(design, REALISED[rows + 1], rcond=None)
    forecast = har_forecast(REALISED)
    expected = beta[0] + features[split - 1] @ beta[1:]
    assert forecast[split] == pytest.approx(expected, rel=1e-9)
    later = beta[0] + features[split + 5] @ beta[1:]
    assert forecast[split + 6] == pytest.approx(later, rel=1e-9)


def test_har_matches_arch_s_own_har_model_on_the_same_window():
    split = FEWEST_HAR
    scaled = REALISED * 1e4
    fitted = arch_model(
        scaled[:split], mean="HAR", lags=[1, 5, 22], vol="constant", rescale=False
    ).fit(disp="off", show_warning=False)
    constant, *slopes = fitted.params.to_numpy()[:4]
    features = har_features(scaled)
    expected = constant + features[split - 1] @ np.array(slopes)
    assert har_forecast(scaled)[split] == pytest.approx(expected, rel=1e-5)


def test_a_har_forecast_is_unchanged_when_later_days_are_deleted_or_changed():
    whole = har_forecast(REALISED)
    for cut in (61, 100, 150):
        assert har_forecast(REALISED[:cut]).tolist() == pytest.approx(
            whole[:cut].tolist(), rel=1e-12, nan_ok=True
        )
    changed = REALISED.copy()
    changed[100:] *= 3
    assert har_forecast(changed)[:101].tolist() == pytest.approx(
        whole[:101].tolist(), rel=1e-12, nan_ok=True
    )


def test_a_har_forecast_that_rests_on_an_unknown_day_is_unknown():
    realised = REALISED.copy()
    realised[100] = np.nan
    forecast = har_forecast(realised)
    assert np.isnan(forecast[101 : 101 + 22]).all()
    assert np.isfinite(forecast[100])
    assert np.isfinite(forecast[124])


def test_har_refits_each_window_and_a_non_positive_forecast_stays_unknown():
    assert REFIT_SESSIONS == 20
    rising = np.linspace(1.0, -1.0, 120)
    assert not (har_forecast(rising) <= 0).any()


def test_the_terciles_table_counts_every_labelled_day_and_its_p_and_l():
    view = view_over()
    output = compute(view, NONE, {})
    rows = output.tables["conditioning_terciles"].to_pylist()
    market = market_of(view)
    by_day = forecast_by_day(market)
    history = np.array([by_day.get(day, np.nan) for day in market.dates])
    labels = dict(zip(market.dates, causal_terciles(history)))
    when = session_dates(len(NETS), MARKET[-len(NETS)]["date"])
    for row in rows:
        chosen = [net for day, net in zip(when, NETS) if labels[day] == row["label"]]
        assert row["days"] == len(chosen)
        assert row["net_pnl"] == sum(chosen)
        assert row["active_days"] == sum(1 for net in chosen if net != 0)
        found = output.items[f"conditioning.{row['label']}"]
        assert found["n"] == len(chosen)
        if chosen:
            assert found["value"] == pytest.approx(sum(chosen) / len(chosen))
        else:
            assert found["value"] is None
    assert sum(row["days"] for row in rows) == len(NETS)
    assert sum(1 for row in rows if row["days"]) >= 2


def test_the_target_table_is_the_raw_day_times_its_size():
    output = compute(view_over(), NONE, {})
    rows = output.tables["conditioning_target"].to_pylist()
    assert len(rows) == len(NETS)
    for row in rows:
        assert row["targeted"] == pytest.approx(row["raw"] * row["size"], rel=1e-12)
    targeted = output.items["conditioning.targeted"]
    assert targeted["value"] == pytest.approx(sum(row["targeted"] for row in rows))
    raw = output.items["conditioning.raw"]
    assert raw["value"] == sum(NETS)
    assert raw["params"]["max_drawdown"] > 0
    assert 0.3 < targeted["params"]["mean_size"] < 3


def test_a_day_s_outputs_do_not_change_when_later_days_are_deleted():
    whole = compute(view_over(), NONE, {}).tables["conditioning_target"].to_pylist()
    cut = 40
    shorter = view_over(
        MARKET[: len(MARKET) - (len(NETS) - cut)], NETS[:cut], len(NETS) - cut
    )
    found = compute(shorter, NONE, {}).tables["conditioning_target"].to_pylist()
    assert found == whole[:cut]


def test_the_har_item_states_its_annualising_and_its_figures_validate():
    output = compute(view_over(), NONE, {})
    found = output.items["conditioning.har"]
    assert found["params"]["annualised"] == "√(A × variance)"
    assert -1 <= found["value"] <= 1
    table = output.tables["conditioning_har"].to_pylist()
    day = next(row for row in MARKET if row["date"] == table[0]["date"])
    expected = 100 * math.sqrt(day["realised_var_1s"] * SESSIONS)
    assert table[0]["realised"] == pytest.approx(expected, rel=1e-12)
    for figure in output.figures.values():
        figure_spec(figure)
    assert set(output.figures) == {
        "conditioning_terciles",
        "conditioning_target",
        "conditioning_har",
    }


def test_without_a_market_table_every_item_needs_one():
    items = compute(daily_view(NETS), NONE, {}).items
    assert {found["needs"] for found in items.values()} == {"market table"}
    assert len(items) == 6


def test_a_short_market_gives_nulls_with_reasons_and_no_failure():
    output = compute(view_over(MARKET[:30], NETS[:5], len(MARKET) - 30), NONE, {})
    assert output.items["conditioning.targeted"]["value"] is None
    assert (
        "fewer than 20 forecasts"
        in output.items["conditioning.raw"]["params"]["reason"]
    )
    assert output.items["conditioning.low"]["value"] is None
    assert output.items["conditioning.har"]["value"] is None
    assert output.tables == {} and output.figures == {}


NEED_P_AND_L = tuple(
    f"conditioning.{name}" for name in ("low", "mid", "high", "raw", "targeted")
)


def days_ending_unknown():
    when = session_dates(len(NETS), MARKET[-len(NETS)]["date"])
    rows = [gap_row(day) for day in gap_days(MARKET[0]["date"], when[0])]
    rows += [day_row(day, net) for day, net in zip(when[:-1], NETS)]
    rows.append(day_row(when[-1], None, net_pnl=None))
    return view_of(rows, market=MARKET, sessions=SESSIONS)


def test_an_unknown_day_leaves_every_p_and_l_item_null():
    items = compute(days_ending_unknown(), NONE, {}).items
    for key in NEED_P_AND_L:
        assert (items[key]["value"], items[key]["n"]) == (None, len(NETS))
        assert items[key]["params"]["reason"] == "a day of unknown P&L"


def test_the_har_forecast_needs_no_p_and_l():
    known = compute(view_over(), NONE, {})
    output = compute(days_ending_unknown(), NONE, {})
    assert output.items["conditioning.har"]["value"] is not None
    assert output.items["conditioning.har"] == known.items["conditioning.har"]
    assert set(output.tables) == {"conditioning_har"}
    assert output.tables["conditioning_har"].equals(known.tables["conditioning_har"])
    assert set(output.figures) == {"conditioning_har"}
    assert figure_spec(output.figures["conditioning_har"]) == figure_spec(
        known.figures["conditioning_har"]
    )


def test_an_unknown_item_keeps_the_method_and_unit_it_has_when_known():
    known = compute(view_over(), NONE, {}).items
    unknown = compute(days_ending_unknown(), NONE, {}).items
    assert set(unknown) == set(known)
    for key in NEED_P_AND_L:
        assert unknown[key]["method"] == known[key]["method"]
        assert unknown[key]["unit"] == known[key]["unit"]


def test_a_flat_realised_variance_is_named_as_what_does_not_vary():
    rows = [row | {"realised_var_1s": 1e-6} for row in MARKET]
    found = compute(view_over(rows), NONE, {}).items["conditioning.har"]
    assert found["value"] is None
    assert found["params"]["reason"] == "the realised variance does not vary"


MOVING, FLAT = np.array([1.0, 2.0, 3.0]), np.full(3, 2.0)


@pytest.mark.parametrize(
    ("forecast", "realised", "reason"),
    [
        (FLAT, MOVING, "the forecast does not vary"),
        (MOVING, FLAT, "the realised variance does not vary"),
    ],
)
def test_an_unknown_har_correlation_names_the_leg_that_does_not_vary(
    forecast, realised, reason
):
    found = {
        "dates": session_dates(3),
        "forecast": forecast,
        "realised": realised,
        "correlation": math.nan,
        "n": 3,
    }
    assert har_outputs(found, SESSIONS)[0]["params"]["reason"] == reason
