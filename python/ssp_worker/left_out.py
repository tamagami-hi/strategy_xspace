from ssp_worker.inputs import SweepView, View

LEFT_OUT = ("left out: an exit had no price", "left out: held across a split or bonus")
PLACES = ("the first run", "the second run")


def left_out_label(metrics: dict | None) -> str | None:
    labels = (metrics or {}).get("labels")
    if not isinstance(labels, list):
        return None
    said = (
        text for text in labels if isinstance(text, str) and text.endswith(LEFT_OUT)
    )
    return "; ".join(said) or None


def of_sweep(view: SweepView) -> str | None:
    labels = [left_out_label(trial.metrics) or "" for trial in view.trials]
    parts = []
    for ending in LEFT_OUT:
        said = sum(ending in label for label in labels)
        if said > 0:
            have = "has" if said == 1 else "have"
            parts.append(f"{said} of {len(labels)} trials {have} positions {ending}")
    return "; ".join(parts) or None


def of_runs(runs) -> str | None:
    labels = [left_out_label(run.metrics) for run in runs]
    said = [f"{place}: {label}" for place, label in zip(PLACES, labels) if label]
    return "; ".join(said) or None


def left_out_of(view) -> str | None:
    if isinstance(view, View):
        return view.left_out
    return of_sweep(view) if isinstance(view, SweepView) else of_runs(view.runs)
