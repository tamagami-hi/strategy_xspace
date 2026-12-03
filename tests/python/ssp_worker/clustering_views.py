import numpy as np
from arch import arch_model
from builders import daily_view, fixed_market, fixed_series

from ssp_worker.analyses.base import Seeded
from ssp_worker.volatility import FEWEST_RETURNS, MODELS, REFIT_SESSIONS

NETS = fixed_series()["daily_pnl"]
MARKET = fixed_market()
NONE = Seeded("1", np.random.default_rng(1))
SESSIONS = 248.0


def view_over(rows=MARKET, nets=NETS):
    start = rows[-len(nets)]["date"]
    held = rows[0]["date"]
    return daily_view(nets, market=rows, start=start, held_from=held, sessions=SESSIONS)


SETTLED = {
    "garch": [0.0, 0.05, 0.1, 0.8],
    "gjr": [0.0, 0.05, 0.05, 0.1, 0.8],
    "egarch": [0.0, 0.01, 0.1, 0.0, 0.9],
}
AT_BOUNDARY = {
    "garch": [0.0, 0.05, 0.1, 0.9],
    "gjr": [0.0, 0.05, 0.05, 0.1, 0.9],
    "egarch": [0.0, 0.01, 0.1, 0.0, 1.0],
}
REVERSED_EFFECT = [0.0, 0.01, -0.1, 0.0, 0.9]
CONVERGED, STOPPED = 0, 9


class StatedFit:
    def __init__(self, values, split, model, params, flag):
        built = arch_model(
            values,
            mean="Constant",
            p=1,
            q=1,
            dist="normal",
            rescale=False,
            **MODELS[model],
        )
        self.fixed = built.fix(params, last_obs=split)
        self.params = self.fixed.params
        self.convergence_flag = flag

    def forecast(self, **asked):
        return self.fixed.forecast(**asked)


def state(monkeypatch, chosen):
    def fit_of(values, split, model):
        window = (split - FEWEST_RETURNS) // REFIT_SESSIONS
        return StatedFit(values, split, model, *chosen(model, window))

    monkeypatch.setattr("ssp_worker.volatility.fit", fit_of)


def settled(model, window):
    return SETTLED[model], CONVERGED
