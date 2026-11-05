"""Write new bounded whole-run fixtures; never rewrite any earlier fixture."""

from __future__ import annotations

import argparse
import importlib
import json
import sys
import tempfile
from pathlib import Path

import zstandard

HERE = Path(__file__).resolve().parent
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
    reader = importlib.import_module("app.bin_codec.reader")
    codec = matrix.MatrixCodec(layout, writer)
    index = rows.INDEX_ROWS[0]
    stock = rows.STOCK_ROWS["M&M"]
    manifest = {"tickvault_commit": commit, "files": []}
    scratch = HERE.parents[3] / ".temp/engine/b4/t7b2/tmp"
    scratch.mkdir(parents=True, exist_ok=True)
    cases = ["regular", "missing", "zero", "slot"]
    with tempfile.TemporaryDirectory(dir=scratch) as temporary:
        for case in cases:
            for date in ["2026-10-29", "2026-10-30"]:
                for kind, ref, model, native in [
                    (
                        matrix.INDEX_FNO,
                        index,
                        writer.IndexFnoBinWriter,
                        reader.IndexFnoBinReader,
                    ),
                    (
                        matrix.STOCKS,
                        stock,
                        writer.StockBinWriter,
                        reader.StockBinReader,
                    ),
                ]:
                    if case == "missing":
                        ref = (
                            rows.INDEX_ROWS[1]
                            if kind == matrix.INDEX_FNO
                            else rows.STOCK_ROWS["RELIANCE"]
                        )
                    if case == "slot":
                        ref = matrix.Row(
                            ref.number,
                            ref.name,
                            ref.second_name,
                            ref.spot_token,
                            ref.lot_size,
                            ref.futures[:1],
                        )
                    path = Path(temporary) / case / kind / f"{date}.bin"
                    path.parent.mkdir(parents=True, exist_ok=True)
                    out = model(path)
                    out.open()
                    out.bind_header(codec.header(kind, date, (ref,)))
                    out.flush_header()
                    values = []
                    for i, second in enumerate([0, 2, 4, 6, 8]):
                        frame = matrix.MatrixFrame(
                            helpers.ist_ms(date, f"09:15:{second:02d}.400"),
                            i,
                            i + 1,
                            (ref,),
                        )
                        built = codec.frame(kind, frame)
                        tuples = []
                        for leg, cells in enumerate(built.legs()):
                            base = (
                                [2_500_000, 10_000, 11_000, 12_000]
                                if kind == matrix.INDEX_FNO
                                else [20_000, 30_000, 31_000, 32_000]
                            )[leg]
                            ltp, bid, ask = (
                                base + i * 10 + 1,
                                base + i * 10,
                                base + i * 10 + 2,
                            )
                            if case == "zero" and i == 0:
                                ltp = 0
                            cells.scalars["ltp"][0] = ltp
                            cells.depth[0]["bid_price"][0] = bid
                            cells.depth[0]["ask_price"][0] = ask
                            cells.depth[0]["bid_qty"][0] = 1_000
                            cells.depth[0]["ask_qty"][0] = 1_000
                            tuples.append([ltp, bid, ask, 1_000, 1_000])
                        out.append_frame(built)
                        values.append({"second": second, "legs": tuples})
                    out.close()
                    with native(path) as opened:
                        assert len(opened) == len(values)
                        for i, value in enumerate(values):
                            got = opened.frame(i)
                            for cells, expected in zip(got.legs(), value["legs"]):
                                assert [
                                    int(cells.scalars["ltp"][0]),
                                    int(cells.depth[0]["bid_price"][0]),
                                    int(cells.depth[0]["ask_price"][0]),
                                    int(cells.depth[0]["bid_qty"][0]),
                                    int(cells.depth[0]["ask_qty"][0]),
                                ] == expected
                    target = HERE / case / kind / (path.name + ".zst")
                    target.parent.mkdir(parents=True, exist_ok=True)
                    data = zstandard.ZstdCompressor(
                        level=17, write_content_size=False, threads=0
                    ).compress(path.read_bytes())
                    if target.exists():
                        assert target.read_bytes() == data
                    else:
                        target.write_bytes(data)
                    if kind == matrix.STOCKS:
                        only = HERE / case / "stock-only" / kind / target.name
                        only.parent.mkdir(parents=True, exist_ok=True)
                        if only.exists():
                            assert only.read_bytes() == data
                        else:
                            only.write_bytes(data)
                    manifest["files"].append(
                        {
                            "path": str(target.relative_to(HERE)),
                            "symbol": ref.name,
                            "values": values,
                            "expiries": [f[1] for f in ref.futures],
                        }
                    )
                chain_path = Path(temporary) / case / "INDICES/NIFTY" / f"{date}.bin"
                chain_path.parent.mkdir(parents=True, exist_ok=True)
                chain_codec = importlib.import_module("fixture_codec").Codec(
                    layout, writer
                )
                chain_frames = [
                    helpers.Frame(
                        helpers.ist_ms(date, f"09:15:{s:02d}.700"), i, 1, [2_420_000]
                    )
                    for i, s in enumerate([1, 3, 5, 7])
                ]
                chain_codec.v2_generations(
                    chain_path, (date, "NIFTY", "2026-11-03"), [chain_frames]
                )
                target = HERE / case / "INDICES/NIFTY" / (chain_path.name + ".zst")
                target.parent.mkdir(parents=True, exist_ok=True)
                data = zstandard.ZstdCompressor(
                    level=17, write_content_size=False, threads=0
                ).compress(chain_path.read_bytes())
                if target.exists():
                    assert target.read_bytes() == data
                else:
                    target.write_bytes(data)
    target = HERE / "manifest.json"
    text = json.dumps(manifest, indent=2, sort_keys=True) + "\n"
    if target.exists():
        assert target.read_text() == text
    else:
        target.write_text(text)
    print("New matrix-run writer tuples reproduced")


if __name__ == "__main__":
    main()
