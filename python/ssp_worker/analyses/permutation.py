import numpy as np
import pyarrow as pa
from scipy import stats

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.figures.distribution import null_distribution
from ssp_worker.inputs import InputRefused, View
from ssp_worker.report import item
from ssp_worker.series import net_series

NAME = "permutation"
REPS = 9999
QUANTILES = (0.005, 0.025, 0.05, 0.25, 0.5, 0.75, 0.95, 0.975, 0.995)
P_VALUE = "permutation.p_value"
MEAN = "permutation.mean_daily_net_pnl"
METHOD = "sign-flip permutation test of the mean daily net P&L, one-sided (above 0)"


def sign_flip(values, reps: int, rng: np.random.Generator):
    if not values or any(value is None for value in values):
        return None, None
    result = stats.permutation_test(
        (np.asarray(values, dtype=np.float64),),
        np.mean,
        permutation_type="samples",
        alternative="greater",
        n_resamples=reps,
        rng=rng,
    )
    return float(result.pvalue), result.null_distribution


def repetitions(parameters: dict) -> int:
    reps = parameters.get("reps", REPS)
    if type(reps) is not int or reps < 1:
        raise InputRefused(f"job.json: {NAME}'s reps must be a whole number from 1")
    return reps


def compute(view: View, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters)
    values = net_series(view)
    p, null = sign_flip(values, reps, seeded.rng)
    n = len(values)
    exact = None if p is None else 2**n <= reps
    params = {"reps": reps, "alternative": "greater", "exact": exact}
    seed = seeded.seed if exact is False else None
    mean = None if p is None else float(np.mean(values))
    output = Output(
        items={
            P_VALUE: item(p, n, "p-value", METHOD, params=params, seed=seed),
            MEAN: item(mean, n, "paise per day", "mean of the daily net P&L"),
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
