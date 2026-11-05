"""Write the expiring and mixed fixture days; never rewrite an earlier fixture.

Run from the repository root, as generate.py is:

    uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 \
        python tests/fixtures/examples/matrix-runs/expiring.py \
        --tickvault /home/nethunter07/PROJECTS/market_data_dwndr

One day, 2026-11-24, the expiry of the current NIFTY and M&M futures in
matrix_days.py, under expiring/, with the same prices generate.py's regular
case writes on its days, so a settlement's price is read off the spot leg.
And one day under mixed/, 2026-10-26: example A's NIFTY chain file copied as
it is, with an INDICES_FnO file captured on the same seconds at MIXED_SECONDS,
for a document that trades an option and a future together.
"""

from __future__ import annotations

import argparse
import importlib
import json
import sys
import tempfile
from pathlib import Path

import zstandard

HERE = Path(__file__).resolve().parent
DATE = "2026-11-24"
MIXED_DATE = "2026-10-26"
MIXED_SECONDS = ["09:20:00", "09:20:01", "15:15:00", "15:15:01"]
sys.dont_write_bytecode = True


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tickvault", type=Path, required=True)
    args = parser.parse_args()
    sys.path.insert(0, str(HERE.parents[1]))
    commit = importlib.import_module("fixture_codec").check_tickvault(args.tickvault)
    helpers = importlib.import_module("generate")
    matrix = importlib.import_module("matrix_codec")
    rows = importlib.import_module("matrix_days")
    sys.path.insert(0, str(args.tickvault / "backend"))
    layout = importlib.import_module("app.bin_codec.layout")
    writer = importlib.import_module("app.bin_codec.writer")
    codec = matrix.MatrixCodec(layout, writer)
    scratch = HERE.parents[3] / ".temp/engine/b4/t7b2/tmp"
    scratch.mkdir(parents=True, exist_ok=True)
    manifest = {"tickvault_commit": commit, "date": DATE, "files": []}
    with tempfile.TemporaryDirectory(dir=scratch) as temporary:
        for kind, ref, model in [
            (matrix.INDEX_FNO, rows.INDEX_ROWS[0], writer.IndexFnoBinWriter),
            (matrix.STOCKS, rows.STOCK_ROWS["M&M"], writer.StockBinWriter),
        ]:
            path = Path(temporary) / kind / f"{DATE}.bin"
            path.parent.mkdir(parents=True, exist_ok=True)
            out = model(path)
            out.open()
            out.bind_header(codec.header(kind, DATE, (ref,)))
            out.flush_header()
            for i, second in enumerate([0, 2, 4, 6, 8]):
                frame = matrix.MatrixFrame(
                    helpers.ist_ms(DATE, f"09:15:{second:02d}.400"), i, i + 1, (ref,)
                )
                built = codec.frame(kind, frame)
                for leg, cells in enumerate(built.legs()):
                    base = (
                        [2_500_000, 10_000, 11_000, 12_000]
                        if kind == matrix.INDEX_FNO
                        else [20_000, 30_000, 31_000, 32_000]
                    )[leg]
                    cells.scalars["ltp"][0] = base + i * 10 + 1
                    cells.depth[0]["bid_price"][0] = base + i * 10
                    cells.depth[0]["ask_price"][0] = base + i * 10 + 2
                    cells.depth[0]["bid_qty"][0] = 1_000
                    cells.depth[0]["ask_qty"][0] = 1_000
                out.append_frame(built)
            out.close()
            target = HERE / "expiring" / kind / (path.name + ".zst")
            target.parent.mkdir(parents=True, exist_ok=True)
            data = zstandard.ZstdCompressor(
                level=17, write_content_size=False, threads=0
            ).compress(path.read_bytes())
            if target.exists():
                assert target.read_bytes() == data
            else:
                target.write_bytes(data)
            manifest["files"].append(str(target.relative_to(HERE)))
    (HERE / "expiring" / "manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n"
    )
    chain = HERE.parent / "INDICES" / "NIFTY" / f"{MIXED_DATE}.bin.zst"
    copied = HERE / "mixed" / "INDICES" / "NIFTY" / chain.name
    copied.parent.mkdir(parents=True, exist_ok=True)
    copied.write_bytes(chain.read_bytes())
    with tempfile.TemporaryDirectory(dir=scratch) as temporary:
        ref = rows.INDEX_ROWS[0]
        path = Path(temporary) / f"{MIXED_DATE}.bin"
        out = writer.IndexFnoBinWriter(path)
        out.open()
        out.bind_header(codec.header(matrix.INDEX_FNO, MIXED_DATE, (ref,)))
        out.flush_header()
        for i, clock in enumerate(MIXED_SECONDS):
            frame = matrix.MatrixFrame(
                helpers.ist_ms(MIXED_DATE, f"{clock}.400"), i, i + 1, (ref,)
            )
            built = codec.frame(matrix.INDEX_FNO, frame)
            for leg, cells in enumerate(built.legs()):
                base = [2_500_000, 2_510_000, 2_520_000, 2_530_000][leg]
                cells.scalars["ltp"][0] = base + i * 100 + 1
                cells.depth[0]["bid_price"][0] = base + i * 100
                cells.depth[0]["ask_price"][0] = base + i * 100 + 2
                cells.depth[0]["bid_qty"][0] = 1_000
                cells.depth[0]["ask_qty"][0] = 1_000
            out.append_frame(built)
        out.close()
        target = HERE / "mixed" / matrix.INDEX_FNO / (path.name + ".zst")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(
            zstandard.ZstdCompressor(
                level=17, write_content_size=False, threads=0
            ).compress(path.read_bytes())
        )
    print("Expiring and mixed days written")


if __name__ == "__main__":
    main()
