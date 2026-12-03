import numpy as np
import plotly.graph_objects as go
import pyarrow as pa
from scipy import optimize, stats

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.analyses.montecarlo import LEVEL, PATHS, ruin_level
from ssp_worker.figures.diagnostics import plain_layout
from ssp_worker.inputs import View
from ssp_worker.report import explained, item
from ssp_worker.series import Days, days_of, excess_returns, trades_of

NAME = "sizing"
DISCRETE = f"{NAME}.kelly_discrete"
CONTINUOUS = f"{NAME}.kelly_continuous"
EMPIRICAL = f"{NAME}.kelly_empirical"
OPTIMAL_F = f"{NAME}.optimal_f"
CURVE = f"{NAME}_curve"
GRID = 21
EDGE = 1 - 1e-9
FEWEST_DAYS = 11
ROWS = 1000
GUIDANCE = (
    "guidance beside the result, never a default size: estimation error and tails "
    "missing from the sample inflate it, and margin and lot sizes cap it"
)
DISCRETE_METHOD = "Kelly's fraction p − q/b from the trades' wins and losses"
CONTINUOUS_METHOD = "Kelly's (μ − r)/σ² on the daily returns on capital"
EMPIRICAL_METHOD = "the multiple of the run's size that maximises mean ln(1 + s·x)"
OPTIMAL_METHOD = "Vince's optimal f on the trades, against the largest loss"
NO_TRADES = "no trades"
NO_LOSS = "no losing trade"
NO_WIN = "no winning trade"
NO_NET_GAIN = "the trades do not net above zero"
NO_LOSING_DAY = "no losing day"
FRACTION = "fraction"
MULTIPLE = "multiple of the run's size"


def discrete_kelly(nets: np.ndarray) -> float | None:
    wins, losses = nets[nets > 0], nets[nets < 0]
    if len(wins) == 0 or len(losses) == 0:
        return None
    chance = len(wins) / (len(wins) + len(losses))
    odds = wins.mean() / abs(losses.mean())
    return chance - (1 - chance) / odds


def why_no_discrete(nets: np.ndarray) -> str:
    if len(nets) == 0:
        return NO_TRADES
    return NO_LOSS if (nets > 0).any() else NO_WIN


def why_no_optimal_f(nets: np.ndarray) -> str:
    if len(nets) == 0:
        return NO_TRADES
    return NO_NET_GAIN if (nets < 0).any() else NO_LOSS


def continuous_kelly(returns: np.ndarray, rate: float) -> float | None:
    variance = returns.var(ddof=1)
    return None if variance == 0 else float((returns.mean() - rate) / variance)


def growth(scale: float, returns: np.ndarray) -> float:
    with np.errstate(divide="ignore", invalid="ignore"):
        return float(np.log1p(scale * returns).mean())


def ceiling_of(returns: np.ndarray) -> float | None:
    lowest = returns.min()
    return None if lowest >= 0 else EDGE / abs(lowest)


def empirical_kelly(returns: np.ndarray) -> float | None:
    ceiling = ceiling_of(returns)
    if ceiling is None:
        return None
    if returns.mean() <= 0:
        return 0.0
    found = optimize.minimize_scalar(
        lambda scale: -growth(scale, returns),
        bounds=(0.0, ceiling),
        method="bounded",
        options={"xatol": ceiling * 1e-9},
    )
    return float(found.x)


def optimal_f(nets: np.ndarray) -> tuple[float, float, float] | None:
    losses = nets[nets < 0]
    if len(losses) == 0 or nets.sum() <= 0:
        return None
    worst = abs(losses.min())
    scaled = nets / worst
    found = optimize.minimize_scalar(
        lambda share: -np.log1p(share * scaled).sum(),
        bounds=(0.0, EDGE),
        method="bounded",
        options={"xatol": 1e-9},
    )
    share = float(found.x)
    geometric = float(np.exp(np.log1p(share * scaled).mean()))
    return share, geometric, float(worst)


def lowest_paths(nets, reps: int, rng: np.random.Generator) -> np.ndarray:
    size = len(nets)
    rows = max(1, ROWS * 500 // size)
    found = []
    for start in range(0, reps, rows):
        drawn = nets[rng.integers(0, size, (min(rows, reps - start), size))]
        found.append(np.cumsum(drawn, axis=1).min(axis=1))
    return np.concatenate(found)


def curve_rows(returns, lowest, capital, level: float, top: float) -> list[dict]:
    rows = []
    for scale in np.linspace(0.0, top, GRID):
        ruined = int((scale * lowest <= -level * capital).sum())
        interval = stats.binomtest(ruined, len(lowest)).proportion_ci(
            confidence_level=LEVEL, method="exact"
        )
        rows.append(
            {
                "multiple": float(scale),
                "growth": growth(scale, returns),
                "ruin": ruined / len(lowest),
                "ruin_low": float(interval.low),
                "ruin_high": float(interval.high),
            }
        )
    return rows


def growth_figure(rows: list[dict], kelly: float) -> go.Figure:
    marks = [
        {
            "type": "line",
            "yref": "paper",
            "x0": kelly * share,
            "x1": kelly * share,
            "y0": 0,
            "y1": 1,
            "line": {"color": "#7f7f7f", "dash": "dash"},
        }
        for share in (0.25, 0.5, 1.0)
    ]
    return go.Figure(
        go.Scatter(
            x=[row["multiple"] for row in rows],
            y=[row["growth"] for row in rows],
            mode="lines",
            name="growth a day",
        ),
        layout=plain_layout(
            "Growth against size, with quarter, half and full Kelly marked",
            "multiple of the run's size",
            "mean log growth a day",
        )
        | {"shapes": marks},
    )


def trade_items(view: View) -> dict:
    trades = trades_of(view)
    size = len(trades.net)
    params = {"reading": GUIDANCE, "counted": trades.counted}
    if not trades.known:
        params |= {"reason": "a trade of unknown P&L"}
        return {
            DISCRETE: item(None, size, FRACTION, DISCRETE_METHOD, params),
            OPTIMAL_F: item(None, size, FRACTION, OPTIMAL_METHOD, params),
        }
    found = optimal_f(trades.net)
    discrete = discrete_kelly(trades.net)
    share = None if found is None else found[0]
    best = {}
    if found is not None:
        best = {"geometric_mean": found[1], "largest_loss_paise": found[2]}
    return {
        DISCRETE: item(
            discrete,
            size,
            FRACTION,
            DISCRETE_METHOD,
            explained(params, discrete, why_no_discrete(trades.net)),
        ),
        OPTIMAL_F: item(
            share,
            size,
            FRACTION,
            OPTIMAL_METHOD,
            explained(params | best, share, why_no_optimal_f(trades.net)),
        ),
    }


def why_no_kelly(days: Days) -> str | None:
    size = len(days.net)
    if not days.known:
        return "a day of unknown P&L"
    if size < FEWEST_DAYS:
        return f"fewer than {FEWEST_DAYS} days: {size}"
    return "the days do not vary" if np.ptp(days.net) == 0 else None


def capital_items(view: View, seeded: Seeded, parameters: dict):
    reps = repetitions(parameters, NAME, PATHS)
    level = ruin_level(parameters)
    days = days_of(view)
    size = len(days.net)
    capital = view.record["capital_paise"]
    params = {"reading": GUIDANCE}
    if capital is None:
        found = {
            CONTINUOUS: item(
                None, size, MULTIPLE, CONTINUOUS_METHOD, params, needs="capital"
            ),
            EMPIRICAL: item(
                None, size, MULTIPLE, EMPIRICAL_METHOD, params, needs="capital"
            ),
        }
        return found, {}, {}
    reason = why_no_kelly(days)
    if reason is not None:
        params |= {"reason": reason}
        found = {
            CONTINUOUS: item(None, size, MULTIPLE, CONTINUOUS_METHOD, params),
            EMPIRICAL: item(None, size, MULTIPLE, EMPIRICAL_METHOD, params),
        }
        return found, {}, {}
    returns = days.net / capital
    excess = excess_returns(days, view.record)
    rate = float((returns - excess.values).mean())
    continuous = continuous_kelly(returns, rate)
    kelly = empirical_kelly(returns)
    fractions = {}
    if kelly is not None:
        fractions = {"half": kelly / 2, "quarter": kelly / 4}
    items = {
        CONTINUOUS: item(continuous, size, MULTIPLE, CONTINUOUS_METHOD, params),
        EMPIRICAL: item(
            kelly,
            size,
            MULTIPLE,
            EMPIRICAL_METHOD,
            explained(params | fractions, kelly, NO_LOSING_DAY),
        ),
    }
    ceiling = ceiling_of(returns)
    if not kelly or ceiling is None:
        return items, {}, {}
    lowest = lowest_paths(days.net, reps, seeded.rng)
    rows = curve_rows(returns, lowest, capital, level, min(2 * kelly, ceiling))
    method = (
        "ruin at fixed lots, the days resampled, at each multiple of the run's size"
    )
    items[RUIN] = item(
        rows[-1]["ruin"],
        size,
        "probability at the curve's last multiple",
        method,
        {"ruin_level": level, "paths": reps, "multiple": rows[-1]["multiple"]},
        [rows[-1]["ruin_low"], rows[-1]["ruin_high"]],
        seeded.seed,
    )
    table = pa.Table.from_pylist(rows)
    return items, {CURVE: table}, {CURVE: growth_figure(rows, kelly)}


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    items, tables, figures = capital_items(view, seeded, parameters)
    return Output(items=items | trade_items(view), tables=tables, figures=figures)


RUIN = f"{NAME}.ruin"
ANALYSIS = Analysis(
    NAME,
    (DISCRETE, CONTINUOUS, EMPIRICAL, OPTIMAL_F, RUIN),
    (CURVE,),
    (CURVE,),
    compute,
)
