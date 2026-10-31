from collections.abc import Callable
from dataclasses import dataclass, field

import numpy as np
import plotly.graph_objects as go
import pyarrow as pa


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
