from __future__ import annotations

import argparse
import hashlib
import importlib
import json
import platform
import subprocess
import sys
import tempfile
from datetime import UTC, datetime, timedelta, timezone
from pathlib import Path

import numpy as np
import zstandard
from scenarios import STRIKE, scenarios

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
IST = timezone(timedelta(hours=5, minutes=30))
EPOCH = datetime(1970, 1, 1, tzinfo=UTC)
COMMAND = (
    "uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 "
    "python tests/fixtures/examples/holds/generate.py "
    "--tickvault /home/nethunter07/PROJECTS/market_data_dwndr"
)


def timestamp(date, clock):
    captured = datetime.fromisoformat(f"{date}T{clock}").replace(tzinfo=IST)
    return (captured - EPOCH) // timedelta(milliseconds=1)


def block(layout, frame, side):
    axis = frame["strikes"]
    columns = {
        column.name: np.zeros(len(axis), dtype=column.dtype)
        for column in layout.RAW_BLOCK_COLUMNS
    }
    for name, value in zip(("ltp", "bid", "ask"), frame[side]):
        columns[name] = np.asarray(
            [0 if value == 0 else value + (strike - STRIKE) // 50 for strike in axis],
            dtype=np.int64,
        )
    for name in ("bid_qty", "ask_qty"):
        columns[name] = np.full(len(axis), 1800, dtype=np.uint64)
    for name, usual in (("oi", 4000), ("volume", 900)):
        value = frame.get(name, {}).get(side, usual)
        columns[name] = np.full(len(axis), value, dtype=np.uint64)
    return layout.RawBlock(columns)


def write(layout, writer, path, given):
    path.parent.mkdir(parents=True, exist_ok=True)
    out = writer.IndexBinWriter(path)
    out.open()
    out.bind_header(
        layout.IndexHeader(
            given["date"], given["underlying"], given["expiry"], 0.052603
        )
    )
    out.flush_header()
    for sequence, frame in enumerate(given["rows"]):
        out.append_frame(
            layout.IndexFrame(
                timestamp(given["date"], frame["clock"]),
                sequence,
                frame["spot"],
                frame["vix"],
                block(layout, frame, "ce"),
                np.asarray(frame["strikes"], dtype=np.int64),
                block(layout, frame, "pe"),
            )
        )
    out.close()


def verify(layout, reader, scan, raw, compressed, given):
    with reader.IndexBinReader(compressed) as opened:
        assert opened.schema_version == 2
        assert len(opened) == len(given["rows"])
        for sequence, expected in enumerate(given["rows"]):
            found = opened.frame(sequence)
            assert found.timestamp_unix_ms == timestamp(
                given["date"], expected["clock"]
            )
            assert found.spot_price == expected["spot"]
            assert found.vix == expected["vix"]
            assert found.strikes.tolist() == expected["strikes"]
            for side, actual in (("ce", found.calls), ("pe", found.puts)):
                wanted = block(layout, expected, side)
                for name in wanted.columns:
                    assert (
                        actual.columns[name].tolist() == wanted.columns[name].tolist()
                    )
    scanned = scan.scan_frames(raw)
    assert not scanned.truncated
    return {"frames": scanned.frames, "raw_bytes": raw.stat().st_size}


def main():
    sys.dont_write_bytecode = True
    parser = argparse.ArgumentParser()
    parser.add_argument("--tickvault", type=Path, required=True)
    tickvault = parser.parse_args().tickvault.resolve()
    dirty = subprocess.check_output(
        [
            "git",
            "--no-optional-locks",
            "-C",
            str(tickvault),
            "status",
            "--porcelain",
            "--",
            "backend/app/bin_codec",
        ],
        text=True,
    ).strip()
    if dirty:
        raise SystemExit("tickvault's codec has local changes; fixtures left untouched")
    commit = subprocess.check_output(
        ["git", "-C", str(tickvault), "rev-parse", "HEAD"], text=True
    ).strip()
    sys.path.insert(0, str(tickvault / "backend"))
    modules = {
        name: importlib.import_module(f"app.bin_codec.{name}")
        for name in ("layout", "writer", "compress", "reader", "scan")
    }
    files = []
    cases = scenarios()
    with tempfile.TemporaryDirectory(
        dir=ROOT / ".temp/engine/tmp", prefix="holds-"
    ) as temporary:
        scratch = Path(temporary)
        for name, days in cases.items():
            for given in days:
                relative = (
                    Path(name)
                    / "INDICES"
                    / given["underlying"]
                    / f"{given['date']}.bin.zst"
                )
                raw = scratch / relative.with_suffix("")
                compressed = scratch / relative
                write(modules["layout"], modules["writer"], raw, given)
                modules["compress"].compress_file(raw, compressed)
                scanned = verify(
                    modules["layout"],
                    modules["reader"],
                    modules["scan"],
                    raw,
                    compressed,
                    given,
                )
                data = compressed.read_bytes()
                target = HERE / relative
                if target.exists() and target.read_bytes() != data:
                    raise SystemExit(
                        f"existing fixture differs: {target}; left untouched"
                    )
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
                files.append(
                    {
                        "path": relative.as_posix(),
                        "sha256": hashlib.sha256(data).hexdigest(),
                        "bytes": len(data),
                        **scanned,
                    }
                )
    manifest = {
        "command": COMMAND,
        "tickvault_commit": commit,
        "python": platform.python_version(),
        "numpy": np.__version__,
        "zstandard": zstandard.__version__,
        "zstd_level": modules["compress"].DEFAULT_LEVEL,
        "files": files,
        "scenarios": cases,
    }
    (HERE / "manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(
        f"verified {len(files)} new hold days in {len(cases)} scenarios with tickvault {commit}"
    )


if __name__ == "__main__":
    main()
