from ssp_worker.analyses import (
    attribution,
    bootstrap,
    breaks,
    charts,
    conditional,
    conditioning,
    cpcv_paths,
    dependence,
    distribution,
    edge_stability,
    margin,
    montecarlo,
    options,
    pair,
    pbo,
    scorecard,
    smile,
    snooped,
    stability,
    sweep_charts,
    walk_forward,
)
from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.analyses.decisions import (
    costs,
    described,
    entry,
    events,
    exits,
    filters,
    holding,
    tail,
    triggers,
)

BUILT = (
    scorecard.ANALYSIS,
    bootstrap.ANALYSIS,
    montecarlo.ANALYSIS,
    distribution.ANALYSIS,
    dependence.ANALYSIS,
    stability.ANALYSIS,
    edge_stability.ANALYSIS,
    conditioning.ANALYSIS,
    conditional.ANALYSIS,
    breaks.ANALYSIS,
    options.ANALYSIS,
    charts.ANALYSIS,
    entry.ANALYSIS,
    filters.ANALYSIS,
    events.ANALYSIS,
    described.ANALYSIS,
    exits.ANALYSIS,
    triggers.ANALYSIS,
    costs.ANALYSIS,
    tail.ANALYSIS,
)
SWEEP_BUILT = (
    snooped.ANALYSIS,
    sweep_charts.ANALYSIS,
    pbo.ANALYSIS,
    cpcv_paths.ANALYSIS,
)
WALK_FORWARD_BUILT = (walk_forward.ANALYSIS, pbo.ANALYSIS, cpcv_paths.ANALYSIS)
COMPARE_BUILT = (pair.ANALYSIS,)
ASKED_FOR = (attribution.ANALYSIS, smile.ANALYSIS, margin.ANALYSIS)
READS_MARKET = tuple(analysis.name for analysis in ASKED_FOR)
READS_EQUITY = (exits.NAME,)
READS_ENTRY_IV = (options.NAME, described.NAME)
READS_FILLS = (conditioning.NAME,)
READS_EVENT_LOG = (triggers.NAME, holding.NAME)
ANALYSES = {
    analysis.name: analysis
    for analysis in BUILT
    + SWEEP_BUILT
    + WALK_FORWARD_BUILT
    + COMPARE_BUILT
    + ASKED_FOR
    + (holding.ANALYSIS,)
}
FULL = tuple(analysis.name for analysis in BUILT)
SWEEP_FULL = tuple(analysis.name for analysis in SWEEP_BUILT)
WALK_FORWARD_FULL = tuple(analysis.name for analysis in WALK_FORWARD_BUILT)
RUN_KINDS = {
    "full": FULL,
    "validation": (bootstrap.NAME, montecarlo.NAME),
    "monte_carlo": (montecarlo.NAME,),
    "regimes": (conditioning.NAME, conditional.NAME, breaks.NAME),
    "margin": (margin.NAME, tail.NAME),
    "attribution": (attribution.NAME, holding.NAME),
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
