from ssp_worker.analyses import bootstrap, montecarlo, permutation
from ssp_worker.analyses.base import Analysis, Output, Seeded

BUILT = (permutation.ANALYSIS, bootstrap.ANALYSIS, montecarlo.ANALYSIS)
ANALYSES = {analysis.name: analysis for analysis in BUILT}
FULL = tuple(ANALYSES)

__all__ = ["ANALYSES", "FULL", "Analysis", "Output", "Seeded"]
