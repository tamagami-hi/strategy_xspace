from ssp_worker.analyses import (
    best_two,
    bootstrap,
    breaks,
    charts,
    clustering,
    conditional,
    conditioning,
    dependence,
    distribution,
    montecarlo,
    options,
    permutation,
    regimes,
    sizing,
    snooped,
    stability,
    sweep_charts,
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
SWEEP_BUILT = (snooped.ANALYSIS, best_two.ANALYSIS, sweep_charts.ANALYSIS)
ANALYSES = {analysis.name: analysis for analysis in BUILT + SWEEP_BUILT}
FULL = tuple(analysis.name for analysis in BUILT)
SWEEP_FULL = tuple(analysis.name for analysis in SWEEP_BUILT)
WALK_FORWARD_FULL = ()

__all__ = [
    "ANALYSES",
    "FULL",
    "SWEEP_FULL",
    "WALK_FORWARD_FULL",
    "Analysis",
    "Output",
    "Seeded",
]
