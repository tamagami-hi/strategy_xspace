from ssp_worker.analyses import (
    best_two,
    bootstrap,
    breaks,
    charts,
    clustering,
    conditional,
    conditioning,
    cpcv_paths,
    dependence,
    distribution,
    montecarlo,
    options,
    pbo,
    permutation,
    regimes,
    sizing,
    snooped,
    stability,
    sweep_charts,
    walk_forward,
)
from ssp_worker.analyses.base import Analysis, Output, Seeded

BUILT = (
    permutation.ANALYSIS,
    bootstrap.ANALYSIS,
    montecarlo.ANALYSIS,
    distribution.ANALYSIS,
    dependence.ANALYSIS,
    stability.ANALYSIS,
    clustering.ANALYSIS,
    conditioning.ANALYSIS,
    conditional.ANALYSIS,
    regimes.MARKOV_ANALYSIS,
    regimes.HMM_ANALYSIS,
    breaks.ANALYSIS,
    options.ANALYSIS,
    sizing.ANALYSIS,
    charts.ANALYSIS,
)
SWEEP_BUILT = (
    snooped.ANALYSIS,
    best_two.ANALYSIS,
    sweep_charts.ANALYSIS,
    pbo.ANALYSIS,
    cpcv_paths.ANALYSIS,
)
WALK_FORWARD_BUILT = (walk_forward.ANALYSIS, pbo.ANALYSIS, cpcv_paths.ANALYSIS)
ANALYSES = {
    analysis.name: analysis for analysis in BUILT + SWEEP_BUILT + WALK_FORWARD_BUILT
}
FULL = tuple(analysis.name for analysis in BUILT)
SWEEP_FULL = tuple(analysis.name for analysis in SWEEP_BUILT)
WALK_FORWARD_FULL = tuple(analysis.name for analysis in WALK_FORWARD_BUILT)
RUN_KINDS = {
    "full": FULL,
    "validation": (permutation.NAME, bootstrap.NAME, montecarlo.NAME),
    "monte_carlo": (montecarlo.NAME,),
    "regimes": (regimes.MARKOV, regimes.HMM, conditional.NAME, breaks.NAME),
}
SWEEP_KINDS = {
    "full": SWEEP_FULL,
    "validation": (snooped.NAME, best_two.NAME, pbo.NAME),
}
WALK_FORWARD_KINDS = {"full": WALK_FORWARD_FULL, "validation": WALK_FORWARD_FULL}

__all__ = [
    "ANALYSES",
    "FULL",
    "RUN_KINDS",
    "SWEEP_FULL",
    "SWEEP_KINDS",
    "WALK_FORWARD_FULL",
    "WALK_FORWARD_KINDS",
    "Analysis",
    "Output",
    "Seeded",
]
