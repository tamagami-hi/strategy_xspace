from ssp_worker.analyses import (
    attribution,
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
    margin,
    montecarlo,
    options,
    pair,
    pbo,
    permutation,
    regimes,
    sign_tests,
    sizing,
    smile,
    snooped,
    stability,
    sweep_charts,
    walk_forward,
)
from ssp_worker.analyses.base import Analysis, Output, Seeded

BUILT = (
    permutation.ANALYSIS,
    sign_tests.ANALYSIS,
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
COMPARE_BUILT = (pair.ANALYSIS,)
ASKED_FOR = (attribution.ANALYSIS, smile.ANALYSIS, margin.ANALYSIS)
READS_MARKET = tuple(analysis.name for analysis in ASKED_FOR)
ANALYSES = {
    analysis.name: analysis
    for analysis in BUILT + SWEEP_BUILT + WALK_FORWARD_BUILT + COMPARE_BUILT + ASKED_FOR
}
FULL = tuple(analysis.name for analysis in BUILT)
SWEEP_FULL = tuple(analysis.name for analysis in SWEEP_BUILT)
WALK_FORWARD_FULL = tuple(analysis.name for analysis in WALK_FORWARD_BUILT)
RUN_KINDS = {
    "full": FULL,
    "validation": (
        permutation.NAME,
        sign_tests.NAME,
        bootstrap.NAME,
        montecarlo.NAME,
    ),
    "monte_carlo": (montecarlo.NAME,),
    "regimes": (regimes.MARKOV, regimes.HMM, conditional.NAME, breaks.NAME),
}
SWEEP_KINDS = {
    "full": SWEEP_FULL,
    "validation": tuple(name for name in SWEEP_FULL if name != sweep_charts.NAME),
}
WALK_FORWARD_KINDS = {"full": WALK_FORWARD_FULL, "validation": WALK_FORWARD_FULL}
COMPARE_FULL = tuple(analysis.name for analysis in COMPARE_BUILT)
COMPARE_KINDS = {"full": COMPARE_FULL, "validation": COMPARE_FULL}

__all__ = [
    "ANALYSES",
    "COMPARE_KINDS",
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
