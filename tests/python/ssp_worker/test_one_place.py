import ast
from pathlib import Path

import pytest

PACKAGE = Path(__file__).resolve().parents[3] / "python" / "ssp_worker"
MOST_LINES = 400


def modules_defining(name: str) -> list[str]:
    found = []
    for path in sorted(PACKAGE.rglob("*.py")):
        for node in ast.parse(path.read_text()).body:
            named = [node.name] if isinstance(node, ast.FunctionDef) else []
            if isinstance(node, ast.Assign):
                named = [target.id for target in node.targets if hasattr(target, "id")]
            if name in named:
                found.append(str(path.relative_to(PACKAGE)))
    return found


@pytest.mark.parametrize(
    ("name", "home"),
    [
        ("PAISE_PER_RUPEE", ["series.py"]),
        ("NEEDS_MARKET", ["series.py"]),
        ("rupees", ["series.py"]),
        ("known_list", ["report.py"]),
        ("optional", []),
        ("NO_MARGIN", ["analyses/margin_known.py"]),
        ("NEEDS_NET", ["analyses/margin_known.py"]),
    ],
)
def test_each_shared_name_is_defined_in_one_place(name, home):
    assert modules_defining(name) == home


def test_every_module_of_the_worker_stays_under_400_lines():
    long = {
        str(path.relative_to(PACKAGE)): lines
        for path in PACKAGE.rglob("*.py")
        if (lines := len(path.read_text().splitlines())) > MOST_LINES
    }
    assert long == {}
