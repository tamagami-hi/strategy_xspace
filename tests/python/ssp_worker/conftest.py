import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

RESULTS = Path(__file__).resolve().parents[1] / "fixtures" / "results"
BASE = RESULTS / "run" / "analysis" / "base"
SEED = "12345678901234567890"
RUN_ID = "0192f5a0-0000-7000-8000-0000000000a1"


@pytest.fixture
def written():
    return json.loads((RESULTS / "values.json").read_text())


def copy_view(target: Path) -> Path:
    shutil.copytree(BASE, target)
    return target


@pytest.fixture
def folder(tmp_path):
    return copy_view(tmp_path / "analysis" / "base")


def write_job(target: Path, analyses=("permutation",), seed=SEED, **changed) -> dict:
    job = {
        "ssp_schema": 1,
        "analysis_id": "0192f5a0-0000-7000-8000-0000000000b1",
        "job_id": "0192f5a0-0000-7000-8000-0000000000c1",
        "kind": "full",
        "scope": {"subject_kind": "run", "run_id": RUN_ID, "view": "base"},
        "folder": str(target),
        "analyses": list(analyses),
        "parameters": {},
        "seed": seed,
    }
    job.update(changed)
    (target / "job.json").write_text(json.dumps(job))
    return job


def run_child(folder: Path, python=sys.executable) -> subprocess.CompletedProcess:
    environment = {
        "PATH": os.environ.get("PATH", ""),
        "HOME": str(folder),
        "PYTHONHASHSEED": "0",
        "OMP_NUM_THREADS": "1",
        "OPENBLAS_NUM_THREADS": "1",
        "MKL_NUM_THREADS": "1",
        "SSP_JOB_DIR": str(folder),
    }
    return subprocess.run(
        [python, "-I", "-m", "ssp_worker.child", str(folder)],
        cwd=folder,
        env=environment,
        capture_output=True,
        text=True,
        timeout=120,
    )
