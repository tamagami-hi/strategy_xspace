"""B3's matrix days whose rows registration cannot key as they stand; generate.py imports this.

Each case is a valid file, written by tickvault's StockBinWriter or
IndexFnoBinWriter like matrix/'s, in a root of its own under matrix_names/:
an index F&O day listing an index the exchange classifier has no row for
(NIFTYNXT50), one whose row names its index otherwise than by capital letters
and digits ("NIFTY 50"), and a stock day whose tradingsymbol holds a colon,
which a key cannot hold. The manifest's key "matrix_names" lists them with what
registration must do with each day, and tickvault's readers read every value
back as written.
"""

from __future__ import annotations

import hashlib

from matrix_codec import INDEX_FNO, STOCKS, MatrixFrame, Row
from matrix_days import DATE, INDEX_ROWS, MONTHS, built, futures, read_back

ROOT = "matrix_names"
ROOTS = (ROOT,)
CASES = (
    (
        "unclassified",
        INDEX_FNO,
        (
            INDEX_ROWS[0],
            Row(
                5,
                "NIFTYNXT50",
                "NIFTY NEXT 50",
                270_857,
                0,
                futures(9_500_021, 25, *MONTHS),
            ),
        ),
        {"registration": "unclassified", "underlyings": ["NIFTYNXT50"]},
    ),
    (
        "not_a_name",
        INDEX_FNO,
        (Row(6, "NIFTY 50", "NIFTY 50", 256_265, 0, futures(9_500_031, 65, *MONTHS)),),
        {"registration": "refused", "kind": "not_an_index_name", "name": "NIFTY 50"},
    ),
    (
        "colon",
        STOCKS,
        (Row(7, "M:M", "M:M", 519_937, 1, futures(14_200_041, 200, *MONTHS)),),
        {"registration": "refused", "kind": "not_a_tradingsymbol", "name": "M:M"},
    ),
)


def build(kit) -> list:
    """One generation of two frames per case, through matrix/'s codec on ``kit``."""
    files = []
    for case, kind, rows, _ in CASES:
        root = f"{ROOT}/{case}"
        frames = [
            MatrixFrame(kit.ist_ms(DATE, f"09:15:{k:02d}.800"), k, k + 1, rows)
            for k in range(2)
        ]
        base = kit.raw / root / kind / f"{DATE}.bin"
        written = kit.mcodec.generations(kind, base, DATE, [(rows, frames)])
        files += [
            built(kit, root, kind, path, got, rows) for path, got in written.items()
        ]
    return files


def section(reader, kit, files, out) -> dict:
    """The manifest's "matrix_names" key, each file read back by tickvault's readers."""
    by_root = {item.root: item for item in files}
    cases = []
    for case, kind, rows, expect in CASES:
        item = by_root[f"{ROOT}/{case}"]
        cases.append(
            {
                "case": case,
                "root": item.root,
                "kind": kind,
                "date": DATE,
                "path": item.path,
                "sha256": hashlib.sha256((out / item.path).read_bytes()).hexdigest(),
                "frames": len(item.matrix_frames),
                "rows": [row.name for row in rows],
                "expect": expect,
                "tickvault_reader": read_back(reader, kit.mcodec, item, out),
            }
        )
    return {"cases": cases}
