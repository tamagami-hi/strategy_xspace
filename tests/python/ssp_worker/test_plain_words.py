import json
import re

import numpy as np
import pytest
from analyses.test_decisions_filters import HISTORY, market_rows
from builders import write_market, write_view
from conftest import write_job
from decision_views import positions_view, straddle

from ssp_worker.analyses import FULL
from ssp_worker.analyses.base import Seeded
from ssp_worker.analyses.decisions import described, filters
from ssp_worker.child import run
from ssp_worker.plain_words import bucket_words, counted_words, exit_words

NONE = Seeded("1", np.random.default_rng(1))
TRADED = 60
FEWEST_FIGURES = 15
INSIDE = re.compile(
    r"\b(positions?|sessions?|clustered|sample|terciles?|percentile|bootstrap"
    r"|replicates?|resamples?|unix|dte|net p&l|expectancy|excursion|mae|mfe)\b"
    r"|[a-z]_[a-z]",
    re.IGNORECASE,
)


def shown_words(found) -> list[str]:
    if isinstance(found, dict):
        own = [
            found[key] for key in ("text", "name") if isinstance(found.get(key), str)
        ]
        return own + [word for each in found.values() for word in shown_words(each)]
    if isinstance(found, list):
        return [word for each in found for word in shown_words(each)]
    return []


@pytest.fixture
def drawn(tmp_path) -> dict:
    market = market_rows(HISTORY + TRADED)
    days = [row["date"] for row in market[HISTORY:]]
    nets = [900 if place % 4 else -1500 for place in range(TRADED)]
    held = [
        straddle(day, place + 1, net, vix=1000 + 7 * place, dte=place % 5)
        for place, (day, net) in enumerate(zip(days, nets))
    ]
    view = positions_view(held, market=market, capital=1_000_000)
    folder = tmp_path / "analysis"
    write_view(folder, view)
    path = tmp_path / "market" / "NIFTY.parquet"
    write_market(path, market)
    table = {"name": "NIFTY", "path": str(path), "closed": []}
    run(folder, write_job(folder, analyses=FULL, market=table))
    return {
        path.stem: json.loads(path.read_text())
        for path in sorted((folder / "figures").glob("*.json"))
    }


def test_no_chart_of_a_run_shows_a_word_from_inside_the_worker(drawn):
    assert len(drawn) >= FEWEST_FIGURES
    found = {
        name: sorted({word for word in shown_words(spec) if INSIDE.search(word)})
        for name, spec in drawn.items()
    }
    assert {name: words for name, words in found.items() if words} == {}


def test_codes_are_said_in_words_and_an_unnamed_one_loses_its_underscores():
    assert exit_words("overall_sl") == "overall stop loss"
    assert exit_words("made_up_later") == "made up later"
    assert bucket_words("vix_percentile", "75-100") == "highest quarter"
    assert bucket_words("dte", "0") == "expiry day"
    assert bucket_words("dte", "4") == "4"
    assert [counted_words(count, "positions") for count in (1, 1200)] == [
        "1 trade",
        "1,200 trades",
    ]


def test_a_breakdown_that_places_no_trade_says_the_cause_that_is_true_of_it():
    market = market_rows(HISTORY - 10)
    held = [straddle(market[-1]["date"], 1, 400, vix=1100)]
    view = positions_view(held, market=market)
    items = (
        filters.compute(view, NONE, {}).items | described.compute(view, NONE, {}).items
    )
    causes = {
        "filters.vix_percentile": "fewer than 20 earlier sessions with India VIX's",
        "filters.gap_size": "fewer than 20 earlier sessions with a known opening gap",
        "described.day_shape": "fewer than 20 earlier sessions of known shape",
        "described.iv_minus_realised": "the run keeps no ATM IV at its entries",
    }
    assert set(items) == set(causes)
    for name, found in items.items():
        assert found["value"] == 0, name
        assert causes[name] in found["params"]["reason"], name
