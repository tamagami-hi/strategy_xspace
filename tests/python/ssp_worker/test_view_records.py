import json
from pathlib import Path

import pyarrow.parquet as pq
import pytest
from builders import marked, record_of, trial_daily, trial_of, write_sweep

from ssp_worker.compare_inputs import read_compare
from ssp_worker.inputs import InputRefused
from ssp_worker.sweep_inputs import read_sweep


def without(path: Path, key: str) -> None:
    record = json.loads(path.read_text())
    del record[key]
    path.write_text(json.dumps(record))


def test_a_trial_s_view_record_of_other_keys_is_refused_naming_them(tmp_path):
    trials = [trial_of(0, [100, -50]), trial_of(1, [10, 20])]
    sweep = write_sweep(tmp_path / "base", trials, tmp_path / "runs")
    without(Path(sweep["trials"][1]["view"]), "capital_paise")
    with pytest.raises(InputRefused, match="run-1/view.json differs .* capital_paise"):
        read_sweep(tmp_path / "base", sweep)


def compared(folder: Path) -> dict:
    runs = []
    for run_id in ("a", "b"):
        view = folder / run_id
        view.mkdir(parents=True)
        pq.write_table(marked(trial_daily([100, -40, 25])), view / "daily.parquet")
        record = record_of(capital=1_000_000) | {"ssp_schema": 1}
        (view / "view.json").write_text(json.dumps(record))
        runs.append(
            {
                "run_id": run_id,
                "daily": str(view / "daily.parquet"),
                "view": str(view / "view.json"),
            }
        )
    return {"runs": runs}


def test_a_compared_run_s_view_record_of_other_keys_is_refused_naming_them(tmp_path):
    compare = compared(tmp_path)
    assert [run.record["capital_paise"] for run in read_compare(compare).runs] == [
        1_000_000,
        1_000_000,
    ]
    without(Path(compare["runs"][0]["view"]), "sessions_per_year")
    with pytest.raises(InputRefused, match="a/view.json differs .* sessions_per_year"):
        read_compare(compare)
