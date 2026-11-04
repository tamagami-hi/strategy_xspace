import hashlib
import itertools
import json
import math
from datetime import date
from pathlib import Path

import numpy as np
import pytest
from builders import day_row, trade_row, view_of
from conftest import RESULTS

from ssp_worker.headline import frame_of, observed
from ssp_worker.inputs import read_view
from ssp_worker.series import trades_of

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
ROOT = Path(__file__).resolve().parents[3]
MANIFEST = RESULTS.parent / "metrics" / "manifest.json"
REGENERATE = "python3 tests/python/fixtures/metrics/generate/regenerate.py"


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


def test_the_written_metrics_are_regenerated_when_what_made_them_changes():
    listed = json.loads(MANIFEST.read_text())["sources"]
    code = sorted(
        path.relative_to(ROOT).as_posix()
        for path in (ROOT / "crates/ssp-core/src/metrics").rglob("*.rs")
    )
    assert set(code) <= set(listed), f"new metrics code: run {REGENERATE}"
    stale = [
        name
        for name, digest in listed.items()
        if hashlib.sha256((ROOT / name).read_bytes()).hexdigest() != digest
    ]
    assert stale == [], f"base_view.json is stale: run {REGENERATE}"


def test_edge_ratio_is_mean_mfe_over_mean_mae_with_one_unit_a_trade(folder):
    trades = trades_of(read_view(folder))
    expected = trades.mfe.mean() / np.abs(trades.mae).mean()
    assert same(expected, json.loads(WRITTEN.read_text())["edge_ratio"]["value"])


def test_sqn_is_root_n_times_the_mean_net_over_its_sd_uncapped(folder):
    nets = trades_of(read_view(folder)).net
    expected = math.sqrt(len(nets)) * nets.mean() / nets.std(ddof=1)
    assert same(expected, json.loads(WRITTEN.read_text())["sqn"]["value"])


def lo_sharpe(excess, sessions):
    size = len(excess)
    lags = math.floor(4 * (size / 100) ** (2 / 9))
    centred = excess - excess.mean()
    spread = centred @ centred
    rho = [centred[lag:] @ centred[:-lag] / spread for lag in range(1, lags + 1)]
    weighted = sum((sessions - lag) * value for lag, value in enumerate(rho, 1))
    radicand = sessions + 2 * weighted
    if radicand <= 0:
        return float("nan")
    return excess.mean() / excess.std(ddof=1) * sessions / math.sqrt(radicand)


def test_sharpe_lo_uses_the_newey_west_lags_over_68_sessions():
    view = shared_view()
    expected = shared("expected.json")["ratios"]["sharpe_lo"]["value"]
    series = shared("series.json")
    nets = np.array([day["net"] for day in series["days"]], dtype=float)
    rates = np.array([day["rate"] for day in series["days"]])
    sessions = view.record["sessions_per_year"]
    excess = nets / series["capital_paise"] - rates / sessions
    assert same(lo_sharpe(excess, sessions), expected)


def test_sharpe_lo_on_the_written_view_is_what_rust_wrote(folder):
    view = read_view(folder)
    frame = frame_of(view)
    rust = json.loads(WRITTEN.read_text())["sharpe_lo"]["value"]
    assert same(lo_sharpe(frame.excess, view.record["sessions_per_year"]), rust)


def every_order(nets):
    deepest, streaks = [], []
    for order in itertools.permutations(nets):
        equity = peak = worst = 0.0
        run = longest = 0
        for net in order:
            equity += net
            peak = max(peak, equity)
            worst = max(worst, peak - equity)
            run = run + 1 if net < 0 else 0
            longest = max(longest, run)
        deepest.append(worst)
        streaks.append(longest)
    return np.array(deepest), np.array(streaks)


def test_the_mc_keys_reshuffle_the_real_trades_against_every_order_of_them(folder):
    rust = json.loads(WRITTEN.read_text())
    deepest, streaks = every_order(trades_of(read_view(folder)).net.tolist())
    median = rust["mc_max_drawdown_p50"]["value"]
    assert np.quantile(deepest, 0.47) <= median <= np.quantile(deepest, 0.53)
    tail = rust["mc_max_drawdown_p95"]["value"]
    assert np.quantile(deepest, 0.93) <= tail <= np.quantile(deepest, 0.97)
    assert rust["mc_loss_streak_p95"]["value"] == np.quantile(streaks, 0.95)
    assert rust["mc_max_drawdown_p50"]["seed"] == "20261104"
