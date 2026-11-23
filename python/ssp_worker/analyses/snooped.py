import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded, repetitions
from ssp_worker.inputs import SweepView
from ssp_worker.report import item
from ssp_worker.snooping import SIZE, snooping
from ssp_worker.trials import Matrix, counts_of, incomplete_reason, matrix_of

NAME = "snooping"
CHECK = f"{NAME}.reality_check"
SPA = f"{NAME}.spa"
STEPM = f"{NAME}.stepm"
MCS = f"{NAME}.mcs"
REPS = 1000
FEWEST_DAYS = 11
FEWEST_TRIALS = 2
AGAINST = "of the trials' daily net P&L against zero"
CHECK_METHOD = f"White's Reality Check, unstudentised, {AGAINST}"
SPA_METHOD = f"Hansen's SPA, studentised, the consistent p-value, {AGAINST}"
STEPM_METHOD = (
    f"Romano–Wolf StepM, non-studentised: raw means compared, {AGAINST}, so a noisy "
    "trial can hide a real edge from it; SPA is the studentised test"
)
MCS_METHOD = "the model confidence set by its max statistic"


def unknown(reason: str, size: int, counts: dict) -> Output:
    params = counts | {"reason": reason}
    return Output(
        items={
            CHECK: item(None, size, "p-value", CHECK_METHOD, params),
            SPA: item(None, size, "p-value", SPA_METHOD, params),
            STEPM: item(None, size, "trials", STEPM_METHOD, params),
            MCS: item(None, size, "trials", MCS_METHOD, params),
        }
    )


def table_of(matrix: Matrix, superior: set, kept: set) -> pa.Table:
    positions = range(len(matrix.trials))
    return pa.table(
        {
            "trial_index": [trial.index for trial in matrix.trials],
            "mean_net_pnl": matrix.pnl.mean(axis=0).tolist(),
            "superior": [place in superior for place in positions],
            "in_confidence_set": [place in kept for place in positions],
        }
    )


def compute(sweep: SweepView, seeded: Seeded, parameters: dict) -> Output:
    reps = repetitions(parameters, NAME, REPS)
    matrix = matrix_of(sweep)
    size, count = matrix.pnl.shape
    counts = counts_of(sweep, matrix)
    reason = incomplete_reason(sweep, matrix)
    if reason is not None:
        return unknown(f"{reason}, and every trial counts", size, counts)
    if size < FEWEST_DAYS:
        return unknown(f"fewer than {FEWEST_DAYS} days: {size}", size, counts)
    if count < FEWEST_TRIALS:
        return unknown(f"fewer than {FEWEST_TRIALS} trials", size, counts)
    if np.ptp(matrix.pnl.mean(axis=1)) == 0:
        return unknown("the trials do not vary", size, counts)
    found = snooping(matrix.pnl, reps, seeded.rng)
    base = counts | {"block": found.block, "reps": reps}
    flat = [matrix.trials[place].index for place in found.spa_flat]
    named = [matrix.trials[place].index for place in found.superior]
    kept = [matrix.trials[place].index for place in found.confidence_set]
    seed = seeded.seed
    return Output(
        items={
            CHECK: item(
                found.reality_check, size, "p-value", CHECK_METHOD, base, seed=seed
            ),
            SPA: item(
                found.spa_consistent,
                size,
                "p-value",
                SPA_METHOD,
                base
                | {
                    "lower": found.spa_lower,
                    "upper": found.spa_upper,
                    "no_variation": flat,
                },
                seed=seed,
            ),
            STEPM: item(
                len(named),
                size,
                "trials",
                STEPM_METHOD,
                base | {"size": SIZE, "superior": named},
                seed=seed,
            ),
            MCS: item(
                len(kept),
                size,
                "trials",
                MCS_METHOD,
                base | {"size": SIZE, "included": kept},
                seed=seed,
            ),
        },
        tables={NAME: table_of(matrix, set(found.superior), set(found.confidence_set))},
    )


ANALYSIS = Analysis(NAME, (CHECK, SPA, STEPM, MCS), (NAME,), (), compute)
