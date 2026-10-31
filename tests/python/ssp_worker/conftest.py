import json
import shutil
from pathlib import Path

import pytest

RESULTS = Path(__file__).resolve().parents[1] / "fixtures" / "results"
BASE = RESULTS / "run" / "analysis" / "base"


@pytest.fixture
def written():
    return json.loads((RESULTS / "values.json").read_text())


@pytest.fixture
def folder(tmp_path):
    copied = tmp_path / "analysis" / "base"
    shutil.copytree(BASE, copied)
    return copied
