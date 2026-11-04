from collections.abc import Callable
from dataclasses import dataclass, field

import numpy as np
import plotly.graph_objects as go
import pyarrow as pa

from ssp_worker.inputs import InputRefused


@dataclass(frozen=True)
class Seeded:
    seed: str
    rng: np.random.Generator


@dataclass
class Output:
    items: dict[str, dict]
    tables: dict[str, pa.Table] = field(default_factory=dict)
    figures: dict[str, go.Figure] = field(default_factory=dict)


@dataclass(frozen=True)
class Analysis:
    name: str
    items: tuple[str, ...]
    tables: tuple[str, ...]
    figures: tuple[str, ...]
    compute: Callable[..., Output]


def repetitions(parameters: dict, name: str, default: int) -> int:
    reps = parameters.get("reps", default)
    if type(reps) is not int or reps < 1:
        raise InputRefused(f"job.json: {name}'s reps must be a whole number from 1")
    return reps
