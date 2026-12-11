import plotly.graph_objects as go

from ssp_worker.figures.diagnostics import labelled, plain_layout


def bars(x, y, title: str, x_title: str, y_title: str, text=None) -> go.Figure:
    return go.Figure(
        go.Bar(x=list(x), y=list(y), text=None if text is None else list(text)),
        layout=labelled(plain_layout(title, x_title, y_title), "x")
        | {"showlegend": False},
    )


def gap(far, mean):
    return None if far is None or mean is None else abs(far - mean)


def error_bars(means, lows, highs) -> dict:
    return {
        "type": "data",
        "array": [gap(high, mean) for high, mean in zip(highs, means)],
        "arrayminus": [gap(low, mean) for low, mean in zip(lows, means)],
    }


def mean_bars(x, means, lows, highs, title, x_title, y_title, text) -> go.Figure:
    figure = bars(x, means, title, x_title, y_title, text)
    figure.update_traces(error_y=error_bars(means, lows, highs))
    return figure
