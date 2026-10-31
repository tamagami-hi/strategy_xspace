import numpy as np
import plotly.graph_objects as go

BINS = 40
OBSERVED = "#d62728"


def null_distribution(null: np.ndarray, observed: float, title: str, axis: str):
    counts, edges = np.histogram(null, bins=BINS)
    centres = (edges[:-1] + edges[1:]) / 2
    marker = {"type": "line", "x0": observed, "x1": observed, "yref": "paper"}
    marker |= {"y0": 0, "y1": 1, "line": {"color": OBSERVED, "width": 2}}
    label = {"x": observed, "y": 1, "yref": "paper", "yanchor": "bottom"}
    label |= {"text": "observed", "showarrow": False}
    return go.Figure(
        go.Bar(
            x=centres.tolist(),
            y=counts.tolist(),
            width=float(edges[1] - edges[0]),
            name="permutations",
        ),
        layout={
            "template": "none",
            "title": {"text": title},
            "xaxis": {"title": {"text": axis}},
            "yaxis": {"title": {"text": "permutations"}},
            "bargap": 0,
            "showlegend": False,
            "shapes": [marker],
            "annotations": [label],
        },
    )
