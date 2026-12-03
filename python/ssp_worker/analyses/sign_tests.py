import numpy as np
from scipy import stats

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import net_series, trades_of

NAME = "sign_tests"
WILCOXON = f"{NAME}.wilcoxon"
WIN_RATE = f"{NAME}.win_rate"
FEWEST_DAYS = 2
MOST_EXACT_DAYS = 50
MOST_ASSIGNED_DAYS = 13
EVEN_CHANCE = 0.5
GREATER = "greater"
ASYMPTOTIC = "asymptotic"
UNIT = "p-value"
WILCOXON_METHOD = (
    "Wilcoxon signed-rank test of the daily net P&L over the kept days, flat days "
    "dropped, one-sided (above 0)"
)
WIN_RATE_METHOD = (
    "binomial test of the trades' win rate against an even chance, flat trades "
    "dropped, one-sided (above 0.5)"
)
WILCOXON_READING = (
    "it tests the pseudo-median under symmetry, not the mean: skewed P&L can pass "
    "with a negative mean, so it sits beside the t-statistic, never as the headline"
)
WIN_RATE_READING = (
    "an even chance tests the median trade, not profit, and trades on one session "
    "are not independent"
)


def why_no_rank(values) -> str | None:
    if None in values:
        return "a day of unknown P&L"
    if len(values) < FEWEST_DAYS:
        return f"fewer than {FEWEST_DAYS} kept days"
    moved = np.count_nonzero(values)
    if moved == 0:
        return "every kept day is flat"
    if moved < FEWEST_DAYS:
        return f"fewer than {FEWEST_DAYS} days that are not flat"
    return None


def rank_method(moved: np.ndarray):
    size = len(moved)
    tied = len(np.unique(np.abs(moved))) < size
    if not tied and size <= MOST_EXACT_DAYS:
        return "exact"
    return (
        stats.PermutationMethod() if tied and size <= MOST_ASSIGNED_DAYS else ASYMPTOTIC
    )


def wilcoxon_item(view: View) -> dict:
    values = net_series(view)
    size = len(values)
    params = {"alternative": GREATER, "reading": WILCOXON_READING}
    reason = why_no_rank(values)
    if reason is not None:
        said = params | {"reason": reason}
        return item(None, size, UNIT, WILCOXON_METHOD, said)
    days = np.asarray(values, dtype=np.float64)
    moved = days[days != 0]
    method = rank_method(moved)
    found = stats.wilcoxon(moved, alternative=GREATER, method=method)
    params |= {
        "statistic": float(found.statistic),
        "zeros_dropped": size - len(moved),
        "exact": method != ASYMPTOTIC,
    }
    return item(float(found.pvalue), size, UNIT, WILCOXON_METHOD, params)


def why_no_count(known: bool, size: int, decided: int) -> str | None:
    if not known:
        return "a trade of unknown P&L"
    if size == 0:
        return "no trades"
    return "every trade is flat" if decided == 0 else None


def win_rate_item(view: View) -> dict:
    trades = trades_of(view)
    size = len(trades.net)
    wins = int((trades.net > 0).sum())
    losses = int((trades.net < 0).sum())
    params = {
        "p0": EVEN_CHANCE,
        "alternative": GREATER,
        "reading": WIN_RATE_READING,
        "counted": trades.counted,
    }
    reason = why_no_count(trades.known, size, wins + losses)
    if reason is not None:
        said = params | {"reason": reason}
        return item(None, size, UNIT, WIN_RATE_METHOD, said)
    found = stats.binomtest(wins, wins + losses, EVEN_CHANCE, alternative=GREATER)
    params |= {
        "wins": wins,
        "losses": losses,
        "zeros_dropped": size - wins - losses,
    }
    return item(float(found.pvalue), size, UNIT, WIN_RATE_METHOD, params)


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    return Output(items={WILCOXON: wilcoxon_item(view), WIN_RATE: win_rate_item(view)})


ANALYSIS = Analysis(NAME, (WILCOXON, WIN_RATE), (), (), compute)
