from dataclasses import dataclass
from typing import NamedTuple

import numpy as np
from arch.bootstrap import (
    MCS,
    RealityCheck,
    StationaryBootstrap,
    StepM,
    optimal_block_length,
)

SIZE = 0.05


class Spa(NamedTuple):
    lower: float
    consistent: float
    upper: float
    left_out: list[int]


@dataclass(frozen=True)
class Snooping:
    reality_check: float
    spa_lower: float
    spa_consistent: float
    spa_upper: float
    spa_left_out: list[int]
    superior: list[int]
    confidence_set: list[int]
    block: int
    reps: int


def block_of(pnl: np.ndarray) -> int:
    length = optimal_block_length(pnl.mean(axis=1))["stationary"].iloc[0]
    return max(1, round(float(length)))


def hansen_spa(pnl: np.ndarray, block: int, reps: int, rng: np.random.Generator) -> Spa:
    size = len(pnl)
    root = np.sqrt(size)
    sampler = StationaryBootstrap(block, pnl, seed=rng)
    drawn = np.array([data[0].mean(axis=0) for data, _ in sampler.bootstrap(reps)])
    scale = root * drawn.std(axis=0)
    usable = scale > 0
    left_out = np.flatnonzero(~usable).tolist()
    means, drawn, scale = pnl.mean(axis=0)[usable], drawn[:, usable], scale[usable]
    seen = max(float((root * means / scale).max()), 0.0)
    kept = means >= -scale / root * np.sqrt(2 * np.log(np.log(size)))
    centres = (np.maximum(means, 0.0), means * kept, means)
    found = []
    for centre in centres:
        simulated = (root * (drawn - centre) / scale).max(axis=1)
        found.append(float((np.maximum(simulated, 0.0) >= seen).mean()))
    return Spa(found[0], found[1], found[2], left_out)


def snooping(pnl: np.ndarray, reps: int, rng: np.random.Generator) -> Snooping:
    losses = -pnl
    benchmark = np.zeros(len(pnl))
    block = block_of(pnl)
    settings = {"block_size": block, "reps": reps, "seed": rng}
    check = RealityCheck(benchmark, losses, **settings)
    check.compute()
    spa = hansen_spa(pnl, block, reps, rng)
    stepwise = StepM(benchmark, losses, size=SIZE, **settings)
    stepwise.compute()
    confidence = MCS(losses, size=SIZE, method="max", **settings)
    confidence.compute()
    return Snooping(
        reality_check=float(check.pvalues["upper"]),
        spa_lower=spa.lower,
        spa_consistent=spa.consistent,
        spa_upper=spa.upper,
        spa_left_out=spa.left_out,
        superior=sorted(int(model) for model in stepwise.superior_models),
        confidence_set=sorted(int(model) for model in confidence.included),
        block=block,
        reps=reps,
    )
