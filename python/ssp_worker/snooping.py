from dataclasses import dataclass

import numpy as np
from arch.bootstrap import (
    MCS,
    RealityCheck,
    StationaryBootstrap,
    StepM,
    optimal_block_length,
)

SIZE = 0.05


@dataclass(frozen=True)
class Snooping:
    reality_check: float
    spa_lower: float
    spa_consistent: float
    spa_upper: float
    superior: list[int]
    confidence_set: list[int]
    block: int
    reps: int


def block_of(pnl: np.ndarray) -> int:
    length = optimal_block_length(pnl.mean(axis=1))["stationary"].iloc[0]
    return max(1, round(float(length)))


def hansen_spa(
    pnl: np.ndarray, block: int, reps: int, rng: np.random.Generator
) -> tuple[float, float, float]:
    size = len(pnl)
    root = np.sqrt(size)
    sampler = StationaryBootstrap(block, pnl, seed=rng)
    drawn = np.array([data[0].mean(axis=0) for data, _ in sampler.bootstrap(reps)])
    scale = root * drawn.std(axis=0)
    usable = scale > 0
    means, drawn, scale = pnl.mean(axis=0)[usable], drawn[:, usable], scale[usable]
    seen = max(float((root * means / scale).max()), 0.0)
    kept = means >= -scale / root * np.sqrt(2 * np.log(np.log(size)))
    centres = (np.maximum(means, 0.0), means * kept, means)
    found = []
    for centre in centres:
        simulated = (root * (drawn - centre) / scale).max(axis=1)
        found.append(float((np.maximum(simulated, 0.0) >= seen).mean()))
    return found[0], found[1], found[2]


def snooping(pnl: np.ndarray, reps: int, rng: np.random.Generator) -> Snooping:
    losses = -pnl
    benchmark = np.zeros(len(pnl))
    block = block_of(pnl)
    settings = {"block_size": block, "reps": reps, "seed": rng}
    check = RealityCheck(benchmark, losses, **settings)
    check.compute()
    lower, consistent, upper = hansen_spa(pnl, block, reps, rng)
    stepwise = StepM(benchmark, losses, size=SIZE, **settings)
    stepwise.compute()
    confidence = MCS(losses, size=SIZE, method="max", **settings)
    confidence.compute()
    return Snooping(
        reality_check=float(check.pvalues["upper"]),
        spa_lower=lower,
        spa_consistent=consistent,
        spa_upper=upper,
        superior=sorted(int(model) for model in stepwise.superior_models),
        confidence_set=sorted(int(model) for model in confidence.included),
        block=block,
        reps=reps,
    )
