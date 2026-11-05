"""Write only T7b1's slot-roll fixture with tickvault's unchanged matrix codec."""

from __future__ import annotations

import argparse
import hashlib
import importlib
import json
import sys
import tempfile
from pathlib import Path

import zstandard

HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tickvault", type=Path, required=True)
    args = parser.parse_args()
    sys.path.insert(0, str(HERE.parent))
    commit = importlib.import_module("fixture_codec").check_tickvault(args.tickvault)
    ist_ms = importlib.import_module("generate").ist_ms
    codec_module = importlib.import_module("matrix_codec")
    MatrixCodec, MatrixFrame, Row = (
        codec_module.MatrixCodec,
        codec_module.MatrixFrame,
        codec_module.Row,
    )
    STOCKS = codec_module.STOCKS
    STOCK_ROWS = importlib.import_module("matrix_days").STOCK_ROWS
    sys.path.insert(0, str(args.tickvault / "backend"))
    layout = importlib.import_module("app.bin_codec.layout")
    writer = importlib.import_module("app.bin_codec.writer")
    reader = importlib.import_module("app.bin_codec.reader")
    codec = MatrixCodec(layout, writer)
    mm = STOCK_ROWS["M&M"]
    rolled = Row(
        mm.number, mm.name, mm.second_name, mm.spot_token, mm.lot_size, mm.futures[1:]
    )
    early = (mm, STOCK_ROWS["RELIANCE"])
    late = (STOCK_ROWS["ABB"], STOCK_ROWS["RELIANCE"], rolled)
    date = "2026-10-29"
    frames = [
        MatrixFrame(ist_ms(date, "09:15:00.400"), 0, 11, early),
        MatrixFrame(
            ist_ms(date, "09:15:02.900"),
            0,
            12,
            late,
            zero_cells=(
                ("fut_current", "bid_qty", 0, 2),
                ("fut_current", "ask_qty", 0, 2),
            ),
        ),
        MatrixFrame(ist_ms(date, "09:15:04.900"), 1, 13, late),
    ]
    scratch = HERE.parents[2] / ".temp/engine/b4/t7b1"
    manifest = {"tickvault_commit": commit, "date": date, "files": []}
    with tempfile.TemporaryDirectory(dir=scratch) as temporary:
        base = Path(temporary) / STOCKS / f"{date}.bin"
        written = codec.generations(
            STOCKS, base, date, [(early, frames[:1]), (late, frames[1:])]
        )
        for path, got in written.items():
            with reader.StockBinReader(path) as opened:
                assert len(opened) == len(got)
                for i, frame in enumerate(got):
                    actual = opened.frame(i)
                    expected = codec.frame(STOCKS, frame)
                    for a, e in zip(actual.legs(), expected.legs()):
                        for column in a.scalars:
                            assert (a.scalars[column] == e.scalars[column]).all()
                        for al, el in zip(a.depth, e.depth):
                            for column in al:
                                assert (al[column] == el[column]).all()
            compressed = zstandard.ZstdCompressor(
                level=17, write_content_size=False, threads=0
            ).compress(path.read_bytes())
            target = HERE / STOCKS / (path.name + ".zst")
            target.parent.mkdir(parents=True, exist_ok=True)
            if target.exists():
                assert target.read_bytes() == compressed, target
            else:
                target.write_bytes(compressed)
            manifest["files"].append(
                {
                    "path": str(target.relative_to(HERE)),
                    "sha256": hashlib.sha256(compressed).hexdigest(),
                    "frames": [f.entry(i + 1) for i, f in enumerate(got)],
                    "rows": [
                        {"symbol": r.name, "futures": [f[1] for f in r.futures]}
                        for r in got[0].rows
                    ],
                }
            )
    text = json.dumps(manifest, indent=2, sort_keys=True) + "\n"
    target = HERE / "manifest.json"
    if target.exists():
        assert target.read_text() == text
    else:
        target.write_text(text)
    print("codec-written slot roll, source gaps and zero L1 quantities reproduced")


if __name__ == "__main__":
    main()
