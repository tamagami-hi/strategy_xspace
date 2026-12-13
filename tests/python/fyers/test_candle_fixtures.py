import importlib.util
import json
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

FIXTURES = Path(__file__).resolve().parents[2] / "fixtures" / "candles"
MANIFEST = json.loads((FIXTURES / "manifest.json").read_text())
PYTHON_314 = Path("/usr/bin/python3.14")
CHAIN = "OHLC/1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst"
RECOMPRESSED = ("sha256", "bytes", "tickvault")


def generator():
    spec = importlib.util.spec_from_file_location(
        "candle_fixture_generate", FIXTURES / "generate.py"
    )
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def without(entry: dict, keys: tuple[str, ...]) -> dict:
    return {k: v for k, v in entry.items() if k not in keys}


def test_every_committed_file_is_the_manifests():
    assert generator().check(FIXTURES, MANIFEST) == []


def test_one_edited_byte_fails_the_check(tmp_path):
    for top in generator().TOPS:
        shutil.copytree(FIXTURES / top, tmp_path / top)
    edited = tmp_path / CHAIN
    data = bytearray(edited.read_bytes())
    data[len(data) // 2] ^= 0x01
    edited.write_bytes(bytes(data))
    assert generator().check(tmp_path, MANIFEST) == [
        f"{CHAIN} differs from the manifest"
    ]


def test_an_unlisted_file_fails_the_check(tmp_path):
    for top in generator().TOPS:
        shutil.copytree(FIXTURES / top, tmp_path / top)
    (tmp_path / "OHLC" / "1MIN" / "stray.bin.zst").write_bytes(b"x")
    assert generator().check(tmp_path, MANIFEST) == [
        "OHLC/1MIN/stray.bin.zst is not in the manifest"
    ]


def test_the_bodies_and_readings_regenerate_through_a_plain_codec(tmp_path):
    module = generator()
    again = json.loads(json.dumps(module.build(tmp_path, module.Plain())))
    for key in module.LISTS:
        assert [without(e, RECOMPRESSED) for e in again[key]] == [
            without(e, RECOMPRESSED) for e in MANIFEST[key]
        ]
    assert [without(e, ("sha256",)) for e in again["broken"]] == [
        without(e, ("sha256",)) for e in MANIFEST["broken"]
    ]
    assert [without(e, ("sha256",)) for e in again["skipped"]] == [
        without(e, ("sha256",)) for e in MANIFEST["skipped"]
    ]


@pytest.mark.skipif(
    not PYTHON_314.is_file(), reason="Python 3.14 writes the zstd files"
)
def test_regenerating_with_python_3_14_reproduces_every_byte(tmp_path):
    subprocess.run(
        [str(PYTHON_314), str(FIXTURES / "generate.py"), "--out", str(tmp_path)],
        check=True,
        capture_output=True,
    )
    module = generator()
    assert module.check(tmp_path, MANIFEST) == []
    regenerated = json.loads((tmp_path / "manifest.json").read_text())
    assert [without(e, ("tickvault",)) for e in regenerated["files"]] == [
        without(e, ("tickvault",)) for e in MANIFEST["files"]
    ]


def test_tickvaults_scanner_saw_every_frame_the_decoders_read():
    for entry in MANIFEST["files"]:
        scanned = entry["tickvault"]
        assert scanned == {
            "frames": entry["frames"],
            "first": entry["stamps"][0],
            "last": entry["stamps"][-1],
            "truncated": False,
        }, entry["path"]


def test_the_fixtures_hold_what_the_plan_names():
    paths = {e["path"] for e in MANIFEST["files"]}
    for wanted in (
        CHAIN,
        "OHLC/1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst",
        "OHLC/1MIN/FUTURES/NSE/NIFTY/2026/2026-10-29.bin.zst",
        "OHLC/1MIN/CHAIN/BSE/SENSEX/2024/2024-03-28.bin.zst",
        "OHLC/1MIN/INDEX/BSE/SENSEX/2024/2024-03-28.bin.zst",
        "OHLC/1MIN/FUTURES/BSE/SENSEX/2024/2024-03-28.bin.zst",
        "OHLC/1MIN/INDEX/NSE/NIFTY/2018/2018-03-02.bin.zst",
    ):
        assert wanted in paths
    assert not any(p.startswith("OHLC/1MIN/CHAIN/NSE/NIFTY/2018") for p in paths)
    versions = {e["version"] for e in MANIFEST["files"] if e["schema"] == "candles"}
    assert versions == {1, 2}
    equity = next(
        e for e in MANIFEST["files"] if "EQUITY/NSE/2024/2024-03-28" in e["path"]
    )
    assert "NSE:M&M-EQ" in [i["symbol"] for i in equity["header"]["instruments"]]
    wide = next(e for e in MANIFEST["files"] if "CHAIN/BSE/SENSEX" in e["path"])
    assert (wide["frames"], wide["tallies"]["calls"]["cells"]) == (375, 375 * 101)
    reasons = sorted(e["reason"] for e in MANIFEST["skipped"])
    assert reasons == ["misnamed", "misnamed", "partial", "wrong_year"]


def test_the_hybrid_seam_is_the_trading_day_before_the_archives_first_day():
    examples = json.loads((FIXTURES.parent / "examples" / "manifest.json").read_text())
    first = min(examples["days"], key=lambda day: day["date"])
    runs = generator().sibling("run_days")
    strikes = [runs.BASE + runs.STEP * (k - runs.ATM) for k in range(runs.STRIKES)]
    assert strikes == examples["strikes"]
    chain = next(e for e in MANIFEST["hybrid_files"] if "/CHAIN/" in e["path"])
    assert chain["path"] == "HYBRID/1MIN/CHAIN/NSE/NIFTY/2026/2026-10-16.bin.zst"
    header = chain["header"]
    assert (header["trading_date"], header["expiry_date"]) == (
        "2026-10-16",
        first["expiry_date"],
    )
    assert first["date"] == "2026-10-19"
    assert chain["frames"] == 375
