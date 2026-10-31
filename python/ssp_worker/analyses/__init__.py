from ssp_worker.analyses import permutation
from ssp_worker.analyses.base import Analysis, Output, Seeded

ANALYSES = {permutation.ANALYSIS.name: permutation.ANALYSIS}
FULL = (permutation.ANALYSIS.name,)

__all__ = ["ANALYSES", "FULL", "Analysis", "Output", "Seeded"]
