import tomllib
from pathlib import Path

PYTHON = Path(__file__).resolve().parents[3] / "python"
DROPPED = ("hmmlearn", "ruptures")


def declared():
    project = tomllib.loads((PYTHON / "pyproject.toml").read_text())["project"]
    return [entry.split(">")[0].split("[")[0] for entry in project["dependencies"]]


def locked():
    lock = tomllib.loads((PYTHON / "uv.lock").read_text())
    return [package["name"] for package in lock["package"]]


def test_the_dropped_models_libraries_are_not_declared():
    assert [name for name in DROPPED if name in declared()] == []


def test_the_dropped_models_libraries_are_not_locked():
    assert [name for name in DROPPED if name in locked()] == []


def test_statsmodels_stays_for_cusum():
    assert "statsmodels" in declared() and "statsmodels" in locked()
