import itertools
import math
from datetime import date, timedelta

import empyrical
import mpmath
import numpy as np
import pandas as pd
import quantstats as qs
import statsmodels.api as sm
from scipy import special, stats
from skfolio.measures import get_drawdowns, ulcer_index
from statsmodels.sandbox.stats.runs import runstest_1samp
from statsmodels.tsa.stattools import acf

from seeded import SplitMix64

MONTE_CARLO_SEED = 20261105
MONTE_CARLO_PATHS = 2_000
REPORT_SEED = 20261104
REPORT_PATHS = 10_000
SUMMATION = 1e-10
EXACT = 1e-12


def entry(value, reference, tolerance=SUMMATION):
    return {"value": value, "reference": reference, "tolerance": tolerance}


def equity_episodes(days, net):
    episodes, equity, peak, peak_day = [], 0, 0, None
    current = None
    for place, (day, value) in enumerate(zip(days, net)):
        equity += value
        if equity >= peak:
            if current is not None:
                current["recovery"] = day.isoformat()
                current["trading_days"] = place - (-1 if peak_day is None else peak_day)
                begun = (
                    days[peak_day]
                    if peak_day is not None
                    else days[0] - timedelta(days=1)
                )
                current["calendar_days"] = (day - begun).days
                episodes.append(current)
                current = None
            peak, peak_day = equity, place
            continue
        depth = peak - equity
        if current is None:
            current = {
                "start": None if peak_day is None else days[peak_day].isoformat(),
                "trough": day.isoformat(),
                "recovery": None,
                "depth": depth,
            }
        elif depth > current["depth"]:
            current["depth"], current["trough"] = depth, day.isoformat()
    if current is not None:
        last = len(days) - 1
        current["trading_days"] = last - (-1 if peak_day is None else peak_day)
        begun = days[peak_day] if peak_day is not None else days[0] - timedelta(days=1)
        current["calendar_days"] = (days[last] - begun).days
        episodes.append(current)
    return episodes


def longest(values, sign):
    best = 0
    for key, group in itertools.groupby(values, key=lambda value: np.sign(value)):
        if key == sign:
            best = max(best, len(list(group)))
    return best


def path_outcome(path):
    equity, peak, deepest = 0, 0, 0
    for value in path:
        equity += value
        peak = max(peak, equity)
        deepest = max(deepest, peak - equity)
    return deepest, longest(path, -1)


def reshuffled(nets, seeded, paths=MONTE_CARLO_PATHS):
    order = list(nets)
    for _ in range(paths):
        for place in range(len(order) - 1, 0, -1):
            other = seeded.below(place + 1)
            order[place], order[other] = order[other], order[place]
        yield order


def resampled(nets, seeded):
    for _ in range(MONTE_CARLO_PATHS):
        yield [nets[seeded.below(len(nets))] for _ in nets]


def monte_carlo(paths):
    outcomes = [path_outcome(path) for path in paths]
    drawdowns = np.array([outcome[0] for outcome in outcomes], dtype=np.float64)
    streaks = np.array([outcome[1] for outcome in outcomes], dtype=np.float64)
    return {
        "max_drawdown_p50": float(np.quantile(drawdowns, 0.5)),
        "max_drawdown_p95": float(np.quantile(drawdowns, 0.95)),
        "loss_streak_p95": float(np.quantile(streaks, 0.95)),
    }


def cornish_fisher(values, tail):
    z = stats.norm.ppf(tail)
    skew, excess = stats.skew(values), stats.kurtosis(values, fisher=True)
    adjusted = (
        z
        + (z**2 - 1) * skew / 6
        + (z**3 - 3 * z) * excess / 24
        - (2 * z**3 - 5 * z) * skew**2 / 36
    )
    return -(np.mean(values) + np.std(values, ddof=1) * adjusted)


def shortfall(values, tail):
    return -np.mean(values[values <= np.quantile(values, tail)])


def by_day(data):
    days = [date.fromisoformat(row["date"]) for row in data["days"]]
    net = np.array([row["net"] for row in data["days"]], dtype=np.float64)
    rates = np.array([row["rate"] for row in data["days"]], dtype=np.float64)
    calendar_days = (days[-1] - days[0]).days + 1
    annual = len(days) * 365.25 / calendar_days
    returns = net / data["capital_paise"]
    excess = returns - rates / annual
    return days, net, rates, annual, returns, excess


def ratio_values(data):
    days, net, _, annual, returns, excess = by_day(data)
    paise = get_drawdowns(net, compounded=False)
    deepest = -paise.min()
    lags = math.floor(4 * (len(net) / 100) ** (2 / 9))
    rho = acf(excess, nlags=lags, adjusted=False, fft=False)[1:]
    radicand = annual + 2 * sum((annual - k) * rho[k - 1] for k in range(1, lags + 1))
    daily = np.mean(excess) / np.std(excess, ddof=1)
    ulcer = 100 * ulcer_index(get_drawdowns(returns, compounded=False))
    frame = pd.Series(net, index=pd.to_datetime(days))
    return {
        "sessions_per_year": entry(annual, "n x 365.25 / calendar days"),
        "sharpe": entry(
            empyrical.sharpe_ratio(excess, annualization=annual),
            "empyrical.sharpe_ratio on the excess series",
        ),
        "sharpe_of_pnl": entry(
            empyrical.sharpe_ratio(returns, annualization=annual),
            "empyrical.sharpe_ratio on P / C, nothing deducted",
        ),
        "sharpe_lo": entry(
            annual / math.sqrt(radicand) * daily,
            "Lo 2002 eq. 20 over statsmodels acf(adjusted=False)",
        ),
        "sharpe_lo_lags": entry(lags, "floor(4 (T/100)^(2/9))", 0.0),
        "sortino": entry(
            empyrical.sortino_ratio(excess, required_return=0, annualization=annual),
            "empyrical.sortino_ratio",
        ),
        "calmar": entry(
            annual * np.mean(net) / deepest,
            "A mean(P) / skfolio get_drawdowns' deepest",
        ),
        "omega_0": entry(
            empyrical.omega_ratio(net, required_return=0.0, annualization=1),
            "empyrical.omega_ratio",
        ),
        "gain_to_pain": entry(
            qs.stats.gain_to_pain_ratio(frame, rf=0, resolution="ME"),
            "quantstats gain_to_pain_ratio, resolution ME",
        ),
        "recovery_factor": entry(np.sum(net) / deepest, "net / skfolio's deepest"),
        "ulcer_index": entry(
            ulcer, "100 x skfolio ulcer_index(get_drawdowns(P / C, compounded=False))"
        ),
        "ulcer_performance": entry(
            100 * annual * np.mean(excess) / ulcer, "100 A mean(e) / UI"
        ),
        "max_drawdown": entry(deepest, "skfolio get_drawdowns, compounded=False", 0.0),
        "time_under_water": entry(
            float(np.mean(paise < 0)), "skfolio get_drawdowns, the share below 0", EXACT
        ),
    }


def inference_values(data):
    _, net, _, _, _, excess = by_day(data)
    size = len(excess)
    lags = math.floor(4 * (size / 100) ** (2 / 9))
    fitted = sm.OLS(net, np.ones(size)).fit(
        cov_type="HAC", cov_kwds={"maxlags": lags, "use_correction": False}
    )
    corrected = sm.OLS(net, np.ones(size)).fit(
        cov_type="HAC", cov_kwds={"maxlags": lags, "use_correction": True}
    )
    daily = np.mean(excess) / np.std(excess, ddof=1)
    skew, kurtosis = stats.skew(excess), stats.kurtosis(excess, fisher=False)
    spread = 1 - skew * daily + (kurtosis - 1) / 4 * daily**2
    return {
        "newey_west_t": entry(
            fitted.tvalues[0], "statsmodels OLS HAC, use_correction=False"
        ),
        "newey_west_t_small_sample": entry(
            corrected.tvalues[0], "the same with use_correction=True, for the record"
        ),
        "excess_daily_sharpe": entry(daily, "numpy, sd at ddof 1"),
        "excess_skew": entry(skew, "scipy.stats.skew"),
        "excess_kurtosis_plain": entry(kurtosis, "scipy.stats.kurtosis(fisher=False)"),
        "sharpe_se_lo": entry(
            math.sqrt((1 + daily**2 / 2) / size), "Lo 2002, sqrt((1 + SR^2 / 2) / T)"
        ),
        "sharpe_se_mo": entry(
            math.sqrt(spread / (size - 1)), "Bailey and Lopez de Prado 2012"
        ),
        "psr_0": entry(
            stats.norm.cdf(daily * math.sqrt(size - 1) / math.sqrt(spread)),
            "Bailey and Lopez de Prado 2012 eq. 11, scipy.stats.norm",
        ),
        "min_trl": entry(
            1 + spread * (stats.norm.ppf(0.95) / daily) ** 2,
            "Bailey and Lopez de Prado 2012 eq. 13, scipy.stats.norm",
        ),
    }


def tail_values(data):
    _, net, _, _, _, _ = by_day(data)
    bench = np.array(data["benchmark"])
    vix = np.array(data["vix_change"])
    jarque = stats.jarque_bera(net)
    return {
        "var_95": entry(
            -empyrical.value_at_risk(net, cutoff=0.05), "empyrical.value_at_risk"
        ),
        "var_99": entry(
            -empyrical.value_at_risk(net, cutoff=0.01), "empyrical.value_at_risk"
        ),
        "es_95": entry(
            -empyrical.conditional_value_at_risk(net, cutoff=0.05),
            "empyrical.conditional_value_at_risk",
        ),
        "es_99": entry(
            -empyrical.conditional_value_at_risk(net, cutoff=0.01),
            "empyrical.conditional_value_at_risk",
        ),
        "es_95_definition": entry(shortfall(net, 0.05), "-mean(P | P <= Q), numpy"),
        "cf_var_95": entry(cornish_fisher(net, 0.05), "Zangari 1996, scipy moments"),
        "tail_ratio": entry(empyrical.tail_ratio(net), "empyrical.tail_ratio"),
        "skew": entry(stats.skew(net), "scipy.stats.skew"),
        "excess_kurtosis": entry(stats.kurtosis(net), "scipy.stats.kurtosis"),
        "jarque_bera_p": entry(jarque.pvalue, "scipy.stats.jarque_bera"),
        "corr_index_oc": entry(np.corrcoef(net, bench)[0, 1], "numpy.corrcoef"),
        "corr_vix_change": entry(stats.pearsonr(net, vix).statistic, "scipy pearsonr"),
        "beta_index": entry(
            stats.linregress(bench, net).slope, "scipy.stats.linregress"
        ),
    }


def trade_values(data):
    nets = np.array([row["net"] for row in data["trades"]], dtype=np.float64)
    wins, losses = nets[nets > 0], nets[nets < 0]
    mfe = np.array([row["mfe"] for row in data["trades"]], dtype=np.float64)
    mae = np.array([row["mae"] for row in data["trades"]], dtype=np.float64)
    scale = np.array([row["scale"] for row in data["trades"]], dtype=np.float64)
    interval = stats.binomtest(len(wins), len(nets)).proportion_ci(0.95, method="exact")
    edge = np.mean(mfe / scale) / np.mean(np.abs(mae) / scale)
    outcome = [value for value in nets if value != 0]
    _, p = runstest_1samp(np.array(outcome), cutoff=0, correction=False)
    return {
        "payoff_ratio": entry(wins.mean() / abs(losses.mean()), "numpy"),
        "profit_factor": entry(wins.sum() / abs(losses.sum()), "numpy"),
        "expectancy": entry(nets.mean(), "numpy"),
        "sqn": entry(
            math.sqrt(len(nets)) * nets.mean() / nets.std(ddof=1), "Tharp 2008, numpy"
        ),
        "win_rate_ci_lo": entry(
            interval.low, "scipy binomtest proportion_ci exact", 1e-9
        ),
        "win_rate_ci_hi": entry(
            interval.high, "scipy binomtest proportion_ci exact", 1e-9
        ),
        "edge_ratio": entry(edge, "Faith 2007, numpy"),
        "edge_ratio_one_unit": entry(
            np.mean(mfe) / np.mean(np.abs(mae)),
            "the same with one unit for every trade",
        ),
        "runs_test_p": entry(p, "statsmodels runstest_1samp, correction=False"),
        "streak_win_trades": entry(longest(nets, 1), "itertools.groupby", 0.0),
        "streak_loss_trades": entry(longest(nets, -1), "itertools.groupby", 0.0),
    }


def series_of_days(data):
    days, net, _, _, _, _ = by_day(data)
    frame = pd.Series(net, index=pd.to_datetime(days))
    weeks = frame.groupby(
        [frame.index.isocalendar().year, frame.index.isocalendar().week]
    ).sum()
    months = frame.groupby([frame.index.year, frame.index.month]).sum()
    return {
        "streak_win_days": entry(longest(net, 1), "itertools.groupby", 0.0),
        "streak_loss_days": entry(longest(net, -1), "itertools.groupby", 0.0),
        "episodes": equity_episodes(days, [int(value) for value in net]),
        "months": [[int(y), int(m), int(v)] for (y, m), v in months.items()],
        "weeks": [[int(y), int(w), int(v)] for (y, w), v in weeks.items()],
    }


def distribution_values():
    mpmath.mp.dps = 60
    points = [round(-12.0 + step * 0.25, 2) for step in range(81)] + [
        -37.0,
        -25.0,
        -1.96,
        1.645,
    ]
    probabilities = [1e-12, 1e-6, 0.001, 0.01, 0.05, 0.3, 0.5, 0.95, 0.999, 1 - 1e-9]
    betas = [
        (0.2, 1.0, 1.0),
        (0.05, 2.5, 7.5),
        (0.7, 40.0, 58.0),
        (0.5, 300.0, 280.0),
        (0.999, 5.0, 0.5),
    ]
    return {
        "normal_cdf": [[x, float(mpmath.ncdf(mpmath.mpf(x)))] for x in points],
        "normal_quantile": [[p, float(special.ndtri(p))] for p in probabilities],
        "regularised_beta": [
            [x, a, b, float(special.betainc(a, b, x))] for x, a, b in betas
        ],
        "beta_quantile": [
            [p, a, b, float(special.betaincinv(a, b, p))]
            for p, (_, a, b) in zip([0.025, 0.5, 0.975, 0.3, 0.9], betas)
        ],
    }


def monte_carlo_values(data):
    nets = [row["net"] for row in data["trades"]]
    return {
        "seed": MONTE_CARLO_SEED,
        "paths": MONTE_CARLO_PATHS,
        "reference": "SplitMix64 in Python, numpy.quantile, the path walked by hand",
        "reshuffle": monte_carlo(reshuffled(nets, SplitMix64(MONTE_CARLO_SEED))),
        "resample": monte_carlo(resampled(nets, SplitMix64(MONTE_CARLO_SEED))),
        "report_seed": REPORT_SEED,
        "report_paths": REPORT_PATHS,
        "report": monte_carlo(reshuffled(nets, SplitMix64(REPORT_SEED), REPORT_PATHS)),
    }
