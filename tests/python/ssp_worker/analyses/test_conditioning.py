import math
from dataclasses import replace
from datetime import date

import numpy as np
import pytest
from builders import (
    daily_view,
    day_row,
    fixed_market,
    fixed_series,
    gap_days,
    gap_row,
    session_dates,
    table_of,
    trade_row,
    view_of,
    with_fills,
)

from ssp_worker.analyses.base import Seeded
from ssp_worker.fills_inputs import FILLS
from ssp_worker.inputs import VIEW_TRADES
from ssp_worker.analyses.conditioning import (
    ANALYSIS,
    CAP,
    compute,
    forecast_by_day,
    lot_steps,
    scaled_sizes,
    whole_lots,
)
from ssp_worker.report import figure_spec
from ssp_worker.series import market_of
from ssp_worker.volatility import causal_terciles, expanding_mean_before

NETS = fixed_series()["daily_pnl"]
MARKET = fixed_market()
NONE = Seeded("1", np.random.default_rng(1))
SESSIONS = 248.0


def view_over(rows=MARKET, nets=NETS, offset=0):
    start = MARKET[len(MARKET) - offset - len(nets)]["date"]
    held = rows[0]["date"]
    view = daily_view(nets, market=rows, start=start, held_from=held, sessions=SESSIONS)
    return with_fills(view)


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
        if row["size"] is None:
            assert (row["raw"], row["targeted"], row["lots"]) == (0, 0, None)
            continue
        assert row["targeted"] == pytest.approx(row["raw"] * row["size"], rel=1e-12)
        assert row["size"] == row["lots"] / row["lot_step"]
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


def test_without_a_market_table_every_item_needs_one():
    items = compute(daily_view(NETS), NONE, {}).items
    assert {found["needs"] for found in items.values()} == {"market table"}
    assert len(items) == 5


def test_a_short_market_gives_nulls_with_reasons_and_no_failure():
    output = compute(view_over(MARKET[:30], NETS[:5], len(MARKET) - 30), NONE, {})
    assert output.items["conditioning.targeted"]["value"] is None
    assert (
        "fewer than 20 forecasts"
        in output.items["conditioning.raw"]["params"]["reason"]
    )
    assert output.items["conditioning.low"]["value"] is None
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


def test_an_unknown_item_keeps_the_method_and_unit_it_has_when_known():
    known = compute(view_over(), NONE, {}).items
    unknown = compute(days_ending_unknown(), NONE, {}).items
    assert set(unknown) == set(known)
    for key in NEED_P_AND_L:
        assert unknown[key]["method"] == known[key]["method"]
        assert unknown[key]["unit"] == known[key]["unit"]


def test_the_figures_validate_and_no_har_forecast_is_written():
    output = compute(view_over(), NONE, {})
    for figure in output.figures.values():
        figure_spec(figure)
    assert set(output.figures) == {"conditioning_terciles", "conditioning_target"}
    assert set(output.tables) == {"conditioning_terciles", "conditioning_target"}
    assert "conditioning.har" not in output.items
    assert "conditioning.har" not in ANALYSIS.items


def test_the_targeted_size_is_capped_at_twice_the_run_s():
    assert CAP == 2.0
    assert whole_lots(3.7, 1) == 2
    assert whole_lots(3.7, 3) == 6
    output = compute(view_over(), NONE, {})
    rows = output.tables["conditioning_target"].to_pylist()
    assert max(row["size"] for row in rows if row["size"] is not None) <= CAP
    targeted = output.items["conditioning.targeted"]
    assert targeted["params"]["cap"] == CAP
    capped = sum(1 for row in rows if row["wanted_size"] > CAP)
    assert targeted["params"]["capped_days"] == capped
    assert "capped at twice the run's size" in targeted["method"]


def test_the_targeted_size_is_rounded_half_up_to_whole_lots():
    assert whole_lots(1.4, 1) == 1
    assert whole_lots(1.5, 1) == 2
    assert whole_lots(0.4, 1) == 0
    assert whole_lots(1.3, 2) == 3
    assert whole_lots(1.25, 2) == 3
    output = compute(view_over(), NONE, {})
    for row in output.tables["conditioning_target"].to_pylist():
        if row["size"] is not None:
            assert row["lots"] == whole_lots(row["wanted_size"], row["lot_step"])
    targeted = output.items["conditioning.targeted"]
    assert "rounded half up to whole lots" in targeted["method"]
    assert "whole lots" in targeted["params"]["rounding"]


def with_second_legs(view, first, second):
    legs = view.trades.to_pylist()
    count = len(legs)
    trades = legs + [
        leg | {"trade_id": count + place + 1, "entry_fill_id": count + place + 1}
        for place, leg in enumerate(legs)
    ]
    fills = [
        {"fill_id": leg["entry_fill_id"], "date": leg["entry_date"], "lots": lots}
        for leg, lots in zip(trades, [first] * count + [second] * count)
    ]
    return replace(
        view,
        trades=table_of(trades, VIEW_TRADES),
        fills=table_of(fills + [{"fill_id": 0, "lots": 7}], FILLS),
    )


def target_steps(view):
    return {
        row["date"]: row["lot_step"]
        for row in compute(view, NONE, {}).tables["conditioning_target"].to_pylist()
        if row["size"] is not None
    }


def test_a_day_s_lot_step_keeps_each_leg_whole_and_in_ratio():
    steps = target_steps(with_second_legs(view_over(), 4, 6))
    assert set(steps.values()) == {2}


def held_overnight(view, place):
    legs = view.trades.to_pylist()
    later = legs[place + 1]
    legs[place] |= {"exit_ts": later["exit_ts"], "exit_price": later["exit_price"]}
    kept = legs[: place + 1] + legs[place + 2 :]
    opened = {leg["entry_fill_id"] for leg in kept}
    fills = [row for row in view.fills.to_pylist() if row["fill_id"] in opened]
    return replace(
        view, trades=table_of(kept, VIEW_TRADES), fills=table_of(fills, FILLS)
    )


def test_an_overnight_position_takes_its_lots_from_its_own_entry_fill():
    view = view_over()
    place = view.trades.num_rows - 10
    output = compute(held_overnight(view, place), NONE, {})
    targeted = output.items["conditioning.targeted"]
    assert targeted["value"] is not None
    rows = output.tables["conditioning_target"].to_pylist()
    later = view.trades.to_pylist()[place + 1]["entry_date"]
    assert next(row for row in rows if row["date"] == later)["lot_step"] == 1


def test_the_targeted_method_says_charges_scale_with_the_size():
    targeted = compute(view_over(), NONE, {}).items["conditioning.targeted"]
    assert "charges" in targeted["method"]


def test_a_leg_that_left_on_a_day_counted_later_gives_its_lots_to_that_later_day():
    first, second, later = session_dates(3, date(2026, 10, 12))
    left = trade_row(first, 0, trade_id=1, entry_fill_id=1) | {
        "exit_ts": trade_row(second, 0)["exit_ts"]
    }
    kept = trade_row(first, 0, trade_id=2, entry_fill_id=2) | {
        "exit_ts": trade_row(later, 0)["exit_ts"]
    }
    days = [day_row(first, 1), gap_row(second), day_row(later, 1)]
    fills = [{"fill_id": 1, "lots": 3}, {"fill_id": 2, "lots": 2}]
    view = replace(view_of(days, [left, kept]), fills=table_of(fills, FILLS))
    assert lot_steps(view, [first, later]) == {first: 1, later: 1}


def test_without_the_fills_the_targeted_p_and_l_is_unknown_saying_why():
    output = compute(replace(view_over(), fills=None), NONE, {})
    targeted = output.items["conditioning.targeted"]
    assert targeted["value"] is None
    assert "fills" in targeted["params"]["reason"]
    assert output.items["conditioning.raw"]["value"] == sum(NETS)
    assert "conditioning_target" not in output.tables
