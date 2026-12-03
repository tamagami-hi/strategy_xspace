import numpy as np
import pyarrow as pa
from scipy import stats

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.figures.distribution import null_distribution
from ssp_worker.inputs import View
from ssp_worker.report import item
from ssp_worker.series import net_series

NAME = "permutation"
REPS = 9999
BATCH = 500
FEWEST_DAYS = 2
QUANTILES = (0.005, 0.025, 0.05, 0.25, 0.5, 0.75, 0.95, 0.975, 0.995)
P_VALUE = "permutation.p_value"
MEAN = "permutation.mean_daily_net_pnl"
METHOD = (
    "sign-flip permutation test of the mean daily net P&L over the kept days, "
    "one-sided (above 0)"
)
READING = (
    "it tests that each kept day's P&L is symmetric about zero and the days "
    "independent; under that null it is exact when it counts all 2^n sign flips "
    "(params.exact), and above reps it is a Monte Carlo estimate from reps random "
    "flips, the observed series counted among them; no test of a zero mean alone holds "
    "its size for every distribution (Bahadur–Savage), and on a skewed P&L with a "
    "zero mean, +1 on 90% of days and −9 on 10% (a premium seller's shape), it "
    "rejects 12.2% of the time at a nominal 5% over 63 days (8,000 simulated runs, "
    "999 flips each); one-sided, so a run that loses every day reads p = 1, not "
    "significantly negative"
)


def why_unknown(values) -> str | None:
    if None in values:
        return "a day of unknown P&L"
    if len(values) < FEWEST_DAYS:
        return f"fewer than {FEWEST_DAYS} kept days"
    return None


def sign_flip(values, reps: int, rng: np.random.Generator):
    if why_unknown(values) is not None:
        return None, None
    result = stats.permutation_test(
        (np.asarray(values, dtype=np.float64),),
        np.mean,
        permutation_type="samples",
        alternative="greater",
        n_resamples=reps,
        batch=BATCH,
        rng=rng,
    )
    return float(result.pvalue), result.null_distribution


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters, NAME, REPS)
    values = net_series(view)
    p, null = sign_flip(values, reps, seeded.rng)
    n = len(values)
    exact = None if p is None else 2**n <= reps
    params = {"reps": reps, "alternative": "greater", "exact": exact}
    params |= {"reading": READING}
    reason = why_unknown(values)
    said = {} if reason is None else {"reason": reason}
    seed = seeded.seed if exact is False else None
    has_mean = bool(values) and None not in values
    mean = float(np.mean(values)) if has_mean else None
    output = Output(
        items={
            P_VALUE: item(p, n, "p-value", METHOD, params=params | said, seed=seed),
            MEAN: item(
                mean,
                n,
                "paise per day",
                "mean of the daily net P&L",
                params={} if has_mean else said,
            ),
        }
    )
    if p is None:
        return output
    quantiles = np.quantile(null, QUANTILES)
    output.tables[NAME] = pa.table(
        {"quantile": list(QUANTILES), "mean_daily_net_pnl": quantiles.tolist()}
    )
    output.figures[NAME] = null_distribution(
        null / 100,
        mean / 100,
        "Sign-flip permutations of the mean daily net P&L",
        "₹ per day",
    )
    return output


ANALYSIS = Analysis(NAME, (P_VALUE, MEAN), (NAME,), (NAME,), compute)
