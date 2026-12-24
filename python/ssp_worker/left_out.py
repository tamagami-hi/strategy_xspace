from ssp_worker.inputs import SweepView, View

LEFT_OUT = "left out: an exit had no price"
PLACES = ("the first run", "the second run")


def left_out_label(metrics: dict | None) -> str | None:
    labels = (metrics or {}).get("labels")
    if not isinstance(labels, list):
        return None
    said = (text for text in labels if isinstance(text, str))
    return next((text for text in said if text.endswith(LEFT_OUT)), None)


def of_sweep(view: SweepView) -> str | None:
    said = sum(left_out_label(trial.metrics) is not None for trial in view.trials)
    if said == 0:
        return None
    have = "has" if said == 1 else "have"
    return f"{said} of {len(view.trials)} trials {have} positions {LEFT_OUT}"


def of_runs(runs) -> str | None:
    labels = [left_out_label(run.metrics) for run in runs]
    said = [f"{place}: {label}" for place, label in zip(PLACES, labels) if label]
    return "; ".join(said) or None


def left_out_of(view) -> str | None:
    if isinstance(view, View):
        return view.left_out
    return of_sweep(view) if isinstance(view, SweepView) else of_runs(view.runs)
