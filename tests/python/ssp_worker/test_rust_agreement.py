import json
import math
from datetime import date
from pathlib import Path

import pytest
from builders import day_row, trade_row, view_of
from conftest import RESULTS

from ssp_worker.headline import frame_of, observed
from ssp_worker.inputs import read_view

WRITTEN = RESULTS.parent / "metrics" / "base_view.json"
SHARED = Path(__file__).resolve().parents[2] / "fixtures" / "examples" / "metrics"
SAME_KEYS = (
    "gross_pnl",
    "net_pnl",
    "trades",
    "days_total",
    "days_traded",
    "pi",
    "win_rate",
    "avg_win",
    "avg_loss",
    "profit_factor",
    "best_day",
    "worst_day",
    "max_drawdown",
    "max_drawdown_trading_days",
    "sharpe",
    "sortino",
    "calmar",
    "psr_0",
    "min_trl",
    "es_95",
)
REFERENCES = (
    ("ratios", "sharpe", "sharpe"),
    ("ratios", "sortino", "sortino"),
    ("ratios", "calmar", "calmar"),
    ("ratios", "max_drawdown", "max_drawdown"),
    ("inference", "psr_0", "psr_0"),
    ("inference", "min_trl", "min_trl"),
    ("tail", "es_95", "es_95"),
    ("trades", "profit_factor", "profit_factor"),
    ("trades", "expectancy", "expectancy_trade"),
)
TOLERANCE = 1e-9


def shared(name):
    return json.loads((SHARED / name).read_text())


def rate_rows(days):
    rows, last = [], None
    for place, day in enumerate(days):
        if day["rate"] != last:
            last = day["rate"]
            rate = round(last * 1e9)
            start = day["date"]
            rows.append({"id": place, "effective_from": start, "rate_ppb": rate})
    return rows


def shared_view():
    series = shared("series.json")
    days, trades = series["days"], series["trades"]
    dates = [date.fromisoformat(day["date"]) for day in days]
    rows = [day_row(when, day["net"]) for when, day in zip(dates, days)]
    ledger = [
        trade_row(dates[place % len(dates)], trade["net"], trade_id=place + 1)
        for place, trade in enumerate(trades)
    ]
    expected = shared("expected.json")["ratios"]["sessions_per_year"]["value"]
    return view_of(
        rows,
        ledger,
        capital=series["capital_paise"],
        rates=rate_rows(days),
        sessions=expected,
    )


def same(found, expected):
    if expected is None:
        return math.isnan(found)
    return found == pytest.approx(expected, rel=TOLERANCE)


@pytest.mark.parametrize("key", SAME_KEYS)
def test_the_worker_agrees_with_rust_s_metrics_json_on_the_same_view(folder, key):
    rust = json.loads(WRITTEN.read_text())[key]["value"]
    assert same(observed(frame_of(read_view(folder)))[key], rust)


def test_the_comparison_is_of_values_that_exist():
    rust = json.loads(WRITTEN.read_text())
    assert all(rust[key]["value"] is not None for key in SAME_KEYS)


@pytest.mark.parametrize(("group", "name", "key"), REFERENCES)
def test_the_worker_meets_the_values_rust_is_tested_on_over_68_sessions(
    group, name, key
):
    expected = shared("expected.json")[group][name]["value"]
    assert same(observed(frame_of(shared_view()))[key], expected)
