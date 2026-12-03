from dataclasses import dataclass

import numpy as np
from scipy import stats

from ssp_worker.inputs import View
from ssp_worker.series import days_of, excess_returns, trades_of

Z_95 = float(stats.norm.ppf(0.95))
SHORTFALL_TAIL = 0.05


@dataclass(frozen=True)
class Frame:
    net: np.ndarray
    gross: np.ndarray
    traded: np.ndarray
    excess: np.ndarray | None
    deducted: bool
    sessions: float | None
    trades: np.ndarray
    wins: np.ndarray
    losses: np.ndarray
    won: np.ndarray
    lost: np.ndarray
    counted: str


def frame_of(view: View) -> Frame:
    days, trades = days_of(view), trades_of(view)
    excess = excess_returns(days, view.record)
    position = {day: place for place, day in enumerate(days.dates)}
    places = np.array([position[day] for day in trades.dates], dtype=np.int64)
    size = len(days.dates)

    def tally(values: np.ndarray) -> np.ndarray:
        return np.bincount(places, weights=values, minlength=size).astype(np.float64)

    positive, negative = trades.net > 0, trades.net < 0
    unread = tally(np.isnan(trades.net) * 1.0) > 0

    def read(values: np.ndarray) -> np.ndarray:
        return np.where(unread, np.nan, tally(values))

    return Frame(
        net=days.net,
        gross=days.gross,
        traded=days.traded * 1.0,
        excess=None if excess is None else excess.values,
        deducted=False if excess is None else excess.deducted,
        sessions=view.record["sessions_per_year"],
        trades=tally(np.ones(len(places))),
        wins=read(positive * 1.0),
        losses=read(negative * 1.0),
        won=read(np.where(positive, trades.net, 0.0)),
        lost=read(np.where(negative, trades.net, 0.0)),
        counted=trades.counted,
    )


def spread(ratio, skew, kurtosis):
    return 1 - skew * ratio + (kurtosis - 1) / 4 * ratio**2


def probabilistic_sharpe(ratio, days, skew, kurtosis, target=0.0):
    deviation = np.sqrt(spread(ratio, skew, kurtosis))
    return stats.norm.cdf((ratio - target) * np.sqrt(days - 1) / deviation)


def min_track_record(ratio, skew, kurtosis, target=0.0):
    edge = ratio - target
    variance = spread(ratio, skew, kurtosis)
    length = 1 + variance * (Z_95 / edge) ** 2
    return np.where((edge > 0) & (variance > 0), length, np.nan)


def underwater(equity: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    peak = np.maximum.accumulate(np.maximum(equity, 0.0), axis=1)
    return peak, peak - equity


def drawdowns(net: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    equity = np.cumsum(net, axis=1)
    peak, depth = underwater(equity)
    size = net.shape[1]
    trough = np.argmax(depth, axis=1)
    rows = np.arange(len(net))
    deepest, top = depth[rows, trough], peak[rows, trough]
    columns = np.arange(size)
    reached = equity >= top[:, None]
    before = reached & (columns <= trough[:, None])
    after = reached & (columns > trough[:, None])
    start = np.where(before.any(axis=1), size - before[:, ::-1].argmax(axis=1), 0)
    end = np.where(after.any(axis=1), after.argmax(axis=1) + 1, size)
    lasting = np.where(deepest > 0, end - start, 0).astype(np.float64)
    unknown = np.isnan(net).any(axis=1)
    return np.where(unknown, np.nan, deepest), np.where(unknown, np.nan, lasting)


def shortfall(net: np.ndarray) -> np.ndarray:
    cut = np.quantile(net, SHORTFALL_TAIL, axis=1, keepdims=True)
    tail = net <= cut
    return -(net * tail).sum(axis=1) / tail.sum(axis=1)


def ratios(frame: Frame, index: np.ndarray) -> dict:
    missing = np.full(len(index), np.nan)
    if frame.excess is None:
        names = ("sharpe", "sortino", "psr_0", "min_trl")
        return {name: missing for name in names}
    excess = frame.excess[index]
    days = excess.shape[1]
    annual = np.sqrt(frame.sessions)
    mean = excess.mean(axis=1)
    daily = mean / excess.std(axis=1, ddof=1)
    downside = np.sqrt((np.minimum(excess, 0.0) ** 2).sum(axis=1) / days)
    skew = stats.skew(excess, axis=1)
    kurtosis = stats.kurtosis(excess, axis=1, fisher=False)
    return {
        "sharpe": daily * annual,
        "sortino": mean / downside * annual,
        "psr_0": probabilistic_sharpe(daily, days, skew, kurtosis),
        "min_trl": min_track_record(daily, skew, kurtosis),
    }


def by_trade(frame: Frame, index: np.ndarray) -> dict:
    trades = frame.trades[index].sum(axis=1)
    wins, losses = frame.wins[index].sum(axis=1), frame.losses[index].sum(axis=1)
    won, lost = frame.won[index].sum(axis=1), frame.lost[index].sum(axis=1)
    return {
        "trades": trades,
        "win_rate": wins / trades,
        "avg_win": won / wins,
        "avg_loss": lost / losses,
        "profit_factor": np.where(lost < 0, won / np.abs(lost), np.nan),
        "expectancy_trade": (won + lost) / trades,
    }


def measures(frame: Frame, index: np.ndarray) -> dict[str, np.ndarray]:
    net = frame.net[index]
    days = net.shape[1]
    traded = frame.traded[index].sum(axis=1)
    deepest, lasting = drawdowns(net)
    sessions = np.nan if frame.sessions is None else frame.sessions
    with np.errstate(divide="ignore", invalid="ignore"):
        found = {
            "gross_pnl": frame.gross[index].sum(axis=1),
            "net_pnl": net.sum(axis=1),
            "days_total": np.full(len(index), float(days)),
            "days_traded": traded,
            "pi": traded / days,
            "best_day": net.max(axis=1),
            "worst_day": net.min(axis=1),
            "max_drawdown": deepest,
            "max_drawdown_trading_days": lasting,
            "calmar": sessions * net.mean(axis=1) / deepest,
            "es_95": shortfall(net),
        }
        return found | by_trade(frame, index) | ratios(frame, index)


def observed(frame: Frame) -> dict[str, float]:
    index = np.arange(len(frame.net))[None, :]
    return {name: float(row[0]) for name, row in measures(frame, index).items()}
