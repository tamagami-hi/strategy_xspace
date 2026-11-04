from ssp_worker.analyses import (
    bootstrap,
    clustering,
    conditioning,
    dependence,
    distribution,
    montecarlo,
    permutation,
    stability,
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
)
ANALYSES = {analysis.name: analysis for analysis in BUILT}
FULL = tuple(ANALYSES)

__all__ = ["ANALYSES", "FULL", "Analysis", "Output", "Seeded"]
