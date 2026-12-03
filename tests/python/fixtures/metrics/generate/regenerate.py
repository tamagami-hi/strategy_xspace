import hashlib
import json
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIXTURES = HERE.parent
ROOT = HERE.parents[4]
TOOL = ROOT / "target" / "scratch" / "debug" / "view-metrics"
VIEW = ROOT / "tests/python/fixtures/results/run/analysis/base/view"
LOCK = HERE / "Cargo.lock"
OPERATOR = ROOT / "tests/fixtures/examples/positions"
POSITIONS = FIXTURES.parent / "positions"


def sources() -> list[Path]:
    code = ROOT / "crates/ssp-core/src"
    return sorted(
        [
            *(code / "metrics").rglob("*.rs"),
            code / "results/summary.rs",
            code / "spec/values.rs",
            HERE / "src/main.rs",
            *(VIEW / name for name in ("daily.parquet", "trades.parquet", "view.json")),
            OPERATOR / "run-01a239b9-trades.json",
            OPERATOR / "run-01a239b9-document.json",
        ]
    )


def digests() -> dict:
    return {
        path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
        for path in sources()
    }


def main() -> None:
    shutil.copy(ROOT / "Cargo.lock", LOCK)
    try:
        subprocess.run(
            ["cargo", "build", "--target-dir", str(ROOT / "target/scratch")],
            cwd=HERE,
            check=True,
        )
    finally:
        LOCK.unlink()
    written = subprocess.run(
        [str(TOOL), str(VIEW)], check=True, capture_output=True, text=True
    )
    (FIXTURES / "base_view.json").write_text(written.stdout)
    summary = str(FIXTURES / "summary.parquet")
    subprocess.run([str(TOOL), "summary", str(VIEW), summary], check=True)
    POSITIONS.mkdir(exist_ok=True)
    trades = OPERATOR / "run-01a239b9-trades.json"
    document = OPERATOR / "run-01a239b9-document.json"
    counted = subprocess.run(
        [str(TOOL), "positions", str(trades), str(document), str(POSITIONS)],
        check=True,
        capture_output=True,
        text=True,
    )
    (POSITIONS / "counted.json").write_text(counted.stdout)
    text = json.dumps({"sources": digests()}, indent=2, sort_keys=True)
    (FIXTURES / "manifest.json").write_text(text + "\n")


if __name__ == "__main__":
    main()
