import json
import math

import numpy as np
import pytest
from conftest import RESULTS, write_job

from ssp_worker.analyses import bootstrap, scorecard
from ssp_worker.analyses.base import Seeded
from ssp_worker.child import run
from ssp_worker.headline import frame_of, observed
from ssp_worker.inputs import InputRefused, read_view
from ssp_worker.metrics_inputs import HEADLINE, METRICS_FILE, read_metrics

WRITTEN = RESULTS.parent / "metrics" / "base_view.json"


def written(**changed):
    figures = json.loads(WRITTEN.read_text()) | {"ssp_schema": 2}
    for name, value in changed.items():
        figures[name] = figures[name] | {"value": value}
    return figures


def place(folder, figures):
    (folder / METRICS_FILE).write_text(json.dumps(figures))


def seeded():
    return Seeded("7", np.random.default_rng(7))


def test_the_view_s_metrics_json_gives_its_headline_figures_and_is_hashed(folder):
    place(folder, written())
    view = read_metrics(folder, read_view(folder))
    rust = json.loads(WRITTEN.read_text())
    assert view.metrics == {name: rust[name]["value"] for name in HEADLINE}
    assert set(view.metrics) == {
        "net_pnl",
        "es_95",
        "max_drawdown",
        "sharpe",
        "calmar",
        "psr_0",
        "min_trl",
    }
    assert METRICS_FILE in view.hashes


SAID = "2 positions left out: an exit had no price"


def test_the_report_says_what_the_view_left_out_and_nothing_where_it_left_none(folder):
    place(folder, written() | {"labels": ["excl. brokerage", SAID]})
    write_job(folder)
    job = json.loads((folder / "job.json").read_text())
    assert run(folder, job)["scope"]["left_out"] == SAID
    place(folder, written())
    assert "left_out" not in run(folder, job)["scope"]


def test_a_view_written_before_its_metrics_json_reads_none(folder):
    view = read_metrics(folder, read_view(folder))
    assert view.metrics is None
    assert METRICS_FILE not in view.hashes


def test_a_figure_rust_left_unknown_stays_unknown(folder):
    place(folder, written(sharpe=None))
    assert math.isnan(read_metrics(folder, read_view(folder)).metrics["sharpe"])


@pytest.mark.parametrize(
    "change",
    [
        lambda figures: figures | {"ssp_schema": 1},
        lambda figures: {k: v for k, v in figures.items() if k != "ssp_schema"},
        lambda figures: {k: v for k, v in figures.items() if k != "es_95"},
        lambda figures: figures | {"sharpe": 1.5},
        lambda figures: figures | {"net_pnl": figures["net_pnl"] | {"value": "10"}},
        lambda figures: figures | {"net_pnl": figures["net_pnl"] | {"value": True}},
        lambda figures: figures | {"es_95": figures["es_95"] | {"unit": "ratio"}},
        lambda figures: figures | {"sharpe": {"n": 8, "unit": "number"}},
    ],
)
def test_a_metrics_json_that_is_not_rust_s_is_refused(folder, change):
    place(folder, change(written()))
    with pytest.raises(InputRefused, match="metrics.json"):
        read_metrics(folder, read_view(folder))


def test_the_bootstrap_states_rust_s_headline_figures_where_the_view_has_them(
    folder,
):
    place(folder, written(net_pnl=1_000_000, es_95=None))
    view = read_metrics(folder, read_view(folder))
    items = bootstrap.compute(view, seeded(), {}).items
    assert items["bootstrap.net_pnl"]["value"] == 1_000_000
    assert items["bootstrap.es_95"]["value"] is None
    rust = json.loads(WRITTEN.read_text())
    items = scorecard.compute(view, seeded(), {}).items
    for name in ("max_drawdown", "sharpe", "calmar"):
        assert items[f"scorecard.{name}"]["value"] == rust[name]["value"]


def test_without_a_metrics_json_the_bootstrap_states_its_own_figures(folder):
    view = read_metrics(folder, read_view(folder))
    items = bootstrap.compute(view, seeded(), {}).items
    found = observed(frame_of(view))
    assert items["bootstrap.net_pnl"]["value"] == found["net_pnl"]


def test_the_child_reads_the_view_s_metrics_json_and_lists_its_hash(folder):
    place(folder, written(net_pnl=1_000_000))
    job = write_job(folder, analyses=("bootstrap",))
    report = run(folder, job)
    manifest = json.loads((folder / "manifest.json").read_text())
    assert METRICS_FILE in manifest["inputs"]
    assert report["items"]["bootstrap.net_pnl"]["value"] == 1_000_000
