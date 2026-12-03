import numpy as np
import pyarrow as pa

from ssp_worker.analyses.base import Analysis, Output, Seeded
from ssp_worker.conditional import (
    conditional_rows,
    conditional_table,
    transition_rows,
    transition_table,
)
from ssp_worker.figures.lines import lines
from ssp_worker.figures.shaded import shaded_equity
from ssp_worker.headline import frame_of
from ssp_worker.inputs import View
from ssp_worker.regimes import (
    TURBULENT,
    Path,
    hmm_features,
    hmm_path,
    markov_path,
)
from ssp_worker.report import explained, item, known_list
from ssp_worker.series import (
    NEEDS_MARKET,
    PAISE_PER_RUPEE,
    Days,
    Market,
    days_of,
    market_of,
    with_warm_up,
)
from ssp_worker.volatility import (
    REFIT_SESSIONS,
    Returns,
    market_returns,
    no_fit,
    too_few,
)

MARKOV, HMM = "regimes_markov", "regimes_hmm"
CAUSAL = (
    "predicted from the day before, with parameters fitted before each window of "
    f"{REFIT_SESSIONS} sessions"
)
METHODS = {
    MARKOV: f"Markov switching of the underlying's returns, two regimes, {CAUSAL}",
    HMM: (
        "Gaussian HMM of the underlying's return and log realised variance, two "
        f"states, {CAUSAL}"
    ),
}
MODELS = {MARKOV: "Markov switching", HMM: "hidden Markov model"}
EQUITY_TITLE = "Equity and its turbulent days, {}: predicted, not smoothed"
PROBABILITY_TITLE = "Predicted probability of the turbulent regime, {}"
LEGEND = "turbulent days, {}"
SINGULAR = "had a singular covariance"
NO_LABEL = "no day of the run has a label"
UNIT = "share of the run's labelled days that were turbulent"


def path_table(path: Path, shown: np.ndarray) -> pa.Table:
    labels = path.labels()
    dates = [day for day, kept in zip(path.dates, shown) if kept]
    return pa.table(
        {
            "date": dates,
            "predicted_turbulent": pa.array(
                known_list(path.predicted[shown, 1]), pa.float64()
            ),
            "filtered_turbulent": pa.array(
                known_list(path.filtered[shown, 1]), pa.float64()
            ),
            "label": pa.array([labels.get(day) for day in dates], pa.string()),
        }
    )


def figures_of(name: str, path: Path, days: Days, labels: list, shown) -> dict:
    model = MODELS[name]
    known = np.isfinite(path.predicted[:, 1]) & shown
    probability = {
        f"{name}_probability": lines(
            [day.isoformat() for day, kept in zip(path.dates, known) if kept],
            {"predicted": path.predicted[known, 1].tolist()},
            PROBABILITY_TITLE.format(model),
            "session",
            "probability",
        )
    }
    if not days.known:
        return probability
    return probability | {
        f"{name}_equity": shaded_equity(
            [day.isoformat() for day in days.dates],
            (np.cumsum(days.net) / PAISE_PER_RUPEE).tolist(),
            [label == TURBULENT for label in labels],
            EQUITY_TITLE.format(model),
            LEGEND.format(model),
        )
    }


def why_no_fit(path: Path) -> str:
    if path.fits == 0:
        return too_few(len(path.dates), "observations")
    return no_fit(path.fits, path.failed - path.singular, SINGULAR)


def outputs_of(name: str, path: Path, market: Market, view: View, seed) -> Output:
    days = days_of(view)
    shown = market.reported(path.dates)
    by_day = path.labels()
    labels = [by_day.get(day) for day in days.dates]
    marked = [label for label in labels if label is not None]
    params = {
        "fits": path.fits,
        "failed": path.failed,
        "refit_sessions": REFIT_SESSIONS,
    }
    if path.fitted is None:
        said = params | {"reason": why_no_fit(path)}
        found = item(None, 0, UNIT, METHODS[name], said)
        return Output(items=with_warm_up({key_of(name): found}, market))
    params |= {
        "fitted": path.fitted,
        "fitted_through": path.fitted_through.isoformat(),
    }
    share = marked.count(TURBULENT) / len(marked) if marked else None
    said = explained(params, share, NO_LABEL)
    found = with_warm_up(
        {key_of(name): item(share, len(marked), UNIT, METHODS[name], said, seed=seed)},
        market,
    )
    tables = {name: path_table(path, shown)}
    if not marked:
        return Output(items=found, tables=tables)
    frame = frame_of(view)
    tables[f"{name}_conditional"] = conditional_table(
        conditional_rows(name, labels, frame, days.dte)
    )
    tables[f"{name}_transitions"] = transition_table(transition_rows(name, labels))
    return Output(
        items=found,
        tables=tables,
        figures=figures_of(name, path, days, labels, shown),
    )


def key_of(name: str) -> str:
    return f"regimes.{name.removeprefix('regimes_')}"


def needs_market(name: str) -> Output:
    found = item(None, 0, UNIT, METHODS[name], needs=NEEDS_MARKET)
    return Output(items={key_of(name): found})


def compute_markov(view: View, seeded: Seeded, parameters: dict) -> Output:
    market: Market | None = market_of(view)
    if market is None:
        return needs_market(MARKOV)
    returns: Returns = market_returns(market)
    return outputs_of(MARKOV, markov_path(returns), market, view, None)


def compute_hmm(view: View, seeded: Seeded, parameters: dict) -> Output:
    market = market_of(view)
    if market is None:
        return needs_market(HMM)
    dates, features = hmm_features(market)
    path = hmm_path(dates, features, int(seeded.seed))
    return outputs_of(HMM, path, market, view, seeded.seed)


def declared(name: str, compute) -> Analysis:
    tables = (name, f"{name}_conditional", f"{name}_transitions")
    figures = (f"{name}_equity", f"{name}_probability")
    return Analysis(name, (key_of(name),), tables, figures, compute)


MARKOV_ANALYSIS = declared(MARKOV, compute_markov)
HMM_ANALYSIS = declared(HMM, compute_hmm)
