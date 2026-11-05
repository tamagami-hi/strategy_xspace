"""tickvault's matrix codec over B1's value scheme, and one port; matrix_days.py uses this.

``MatrixCodec`` is given tickvault's own ``layout`` and ``writer`` modules, so
this module imports nothing of tickvault's itself. Valid files go through
``StockBinWriter`` and ``IndexFnoBinWriter``, one open, bind, flush, append
and close cycle per capture generation, each file named by
``writer.resolve_segment_path`` as tickvault's capture names it. Headers,
broken or not, go through ``encode_stock_header`` and
``encode_index_fno_header``. Frames tickvault's writer would refuse go
through a port of ``writer.encode_stock_frame`` without its
``InstrColumns.validate`` calls, checked byte-equal to the real encoder on a
valid frame.
"""

from __future__ import annotations

import struct
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

# The header rate of tickvault's own tests. This project decodes it and never uses it.
RATE = 0.052603
LEGS = ("spot", "fut_current", "fut_mid", "fut_far")
STOCKS = "STOCKS"
INDEX_FNO = "INDICES_FnO"
KINDS = {STOCKS: "stock", INDEX_FNO: "index_fno"}


@dataclass(frozen=True)
class Row:
    """One instrument row of a matrix header: its number in the value scheme."""

    number: int
    name: str
    second_name: str
    spot_token: int
    lot_size: int
    futures: tuple[tuple[int, str, int], ...]


@dataclass
class MatrixFrame:
    """One matrix data frame as written, with the reader's expected verdict on it."""

    ts: int
    seq: int
    mark: int
    rows: tuple[Row, ...]
    expect: str = "kept"
    zero_cells: tuple[tuple[str, str, int | None, int], ...] = ()
    depth_levels: int | None = None
    extra: dict = field(default_factory=dict)

    def entry(self, ordinal: int, tag: int = 1, expect: str | None = None) -> dict:
        found = {
            "ordinal": ordinal,
            "tag": tag,
            "timestamp_ms": self.ts,
            "sequence": self.seq,
            "mark": self.mark,
            "rows": [row.number for row in self.rows],
            "expect": expect or self.expect,
        }
        if self.zero_cells:
            found["zero_cells"] = [
                {"leg": leg, "column": column, "level": level, "position": position}
                for leg, column, level, position in self.zero_cells
            ]
        if self.depth_levels is not None:
            found["depth_levels"] = self.depth_levels
        return found | self.extra


def scalar_value(
    name: str, prices: list[str], quantities: list[str], leg: int, s: int, m: int
):
    if name in prices:
        return (
            100_000_000
            + 10_000_000 * leg
            + 100_000 * s
            + 1_000 * m
            + 10 * prices.index(name)
        )
    q = quantities.index(name)
    return 1_000_000_000 * (q + 1) + 10_000_000 * leg + 100_000 * s + 1_000 * m


def depth_value(name: str, level: int, leg: int, s: int, m: int) -> int:
    side = 0 if name.startswith("bid") else 1
    if name.endswith("price"):
        return (
            500_000_000
            + 10_000_000 * leg
            + 100_000 * s
            + 1_000 * m
            + 100 * level
            + 10 * side
        )
    if name.endswith("qty"):
        return (
            8_000_000_000
            + 1_000_000_000 * level
            + 10_000_000 * leg
            + 100_000 * s
            + 1_000 * m
            + side
        )
    return 1_000_000 * (leg + 1) + 100_000 * level + 1_000 * s + 10 * m + side


class MatrixCodec:
    """tickvault's matrix codec, plus the unchecked frame port, over the value scheme."""

    def __init__(self, layout, writer):
        self.layout = layout
        self.writer = writer
        self.prices = [c.name for c in layout.INSTR_SCALAR_COLUMNS if c.is_price]
        self.quantities = [
            c.name for c in layout.INSTR_SCALAR_COLUMNS if not c.is_price
        ]

    def instr(self, frame: MatrixFrame, leg: int):
        layout = self.layout
        numbers = [row.number for row in frame.rows]
        scalars = {}
        for col in layout.INSTR_SCALAR_COLUMNS:
            values = [
                scalar_value(col.name, self.prices, self.quantities, leg, s, frame.mark)
                for s in numbers
            ]
            scalars[col.name] = np.asarray(values, dtype=col.dtype)
        depth = []
        for level in range(frame.depth_levels or layout.DEPTH_LEVELS):
            depth.append(
                {
                    col.name: np.asarray(
                        [
                            depth_value(col.name, level, leg, s, frame.mark)
                            for s in numbers
                        ],
                        dtype=col.dtype,
                    )
                    for col in layout.DEPTH_LEVEL_COLUMNS
                }
            )
        for cell_leg, column, level, position in frame.zero_cells:
            if LEGS.index(cell_leg) != leg:
                continue
            target = scalars if level is None else depth[level]
            target[column][position] = 0
        return layout.InstrColumns(scalars, depth)

    def frame(self, kind: str, frame: MatrixFrame):
        legs = [self.instr(frame, leg) for leg in range(len(LEGS))]
        model = self.layout.StockFrame if kind == STOCKS else self.layout.IndexFnoFrame
        return model(frame.ts, frame.seq, *legs)

    def header(self, kind: str, trading_date: str, rows, schema: int | None = None):
        layout = self.layout

        def futures(row: Row) -> list:
            return [layout.FutureRef(t, e, lot) for t, e, lot in row.futures]

        if kind == STOCKS:
            refs = [
                layout.StockRef(
                    r.name, r.second_name, r.spot_token, r.lot_size, futures(r)
                )
                for r in rows
            ]
            header = layout.StockHeader(trading_date, RATE, refs)
        else:
            refs = [
                layout.IndexFnoRef(r.name, r.second_name, r.spot_token, futures(r))
                for r in rows
            ]
            header = layout.IndexFnoHeader(trading_date, RATE, refs)
        if schema is not None:
            header.schema_version = schema
        return header

    def header_bytes(self, kind: str, header) -> bytes:
        if kind == STOCKS:
            return self.writer.encode_stock_header(header)
        return self.writer.encode_index_fno_header(header)

    def frame_bytes(self, kind: str, frame: MatrixFrame) -> bytes:
        built = self.frame(kind, frame)
        if kind == STOCKS:
            return self.writer.encode_stock_frame(built, len(frame.rows))
        return self.writer.encode_index_fno_frame(built, len(frame.rows))

    def frame_unchecked(
        self,
        kind: str,
        frame: MatrixFrame,
        tag: int | None = None,
        short_vector: bool = False,
    ) -> bytes:
        """``writer.encode_stock_frame`` without ``validate()``: same calls, same order.

        ``short_vector`` drops the last value of fut_far's last depth level's ask_orders.
        """
        layout = self.layout
        built = self.frame(kind, frame)
        if short_vector:
            last = built.fut_far.depth[-1]
            last["ask_orders"] = last["ask_orders"][:-1]
        out = bytearray()
        layout.put_u32(out, layout.TAG_DATA if tag is None else tag)
        layout.put_u64(out, built.timestamp_unix_ms)
        layout.put_u64(out, built.sequence)
        for leg in built.legs():
            for col in layout.INSTR_SCALAR_COLUMNS:
                layout.put_vec(out, leg.scalars[col.name], col.dtype)
            layout.put_u64(out, len(leg.depth))
            for level in leg.depth:
                for col in layout.DEPTH_LEVEL_COLUMNS:
                    layout.put_vec(out, level[col.name], col.dtype)
        return bytes(out)

    def framed(self, payloads) -> bytes:
        return b"".join(self.layout.frame_bytes(payload) for payload in payloads)

    def generations(
        self, kind: str, base: Path, trading_date: str, generations
    ) -> dict:
        """One writer cycle per generation, each file named by ``resolve_segment_path``.

        Returns, per file written, its frames in file order.
        """
        model = (
            self.writer.StockBinWriter
            if kind == STOCKS
            else self.writer.IndexFnoBinWriter
        )
        base.parent.mkdir(parents=True, exist_ok=True)
        written: dict[Path, list[MatrixFrame]] = {}
        for rows, frames in generations:
            path = self.writer.resolve_segment_path(base, len(rows), KINDS[kind])
            out = model(path)
            out.open()
            out.bind_header(self.header(kind, trading_date, rows))
            out.flush_header()
            for frame in frames:
                out.append_frame(self.frame(kind, frame))
            out.close()
            written.setdefault(path, []).extend(frames)
        return written


def header_entry(kind: str, schema: int, trading_date: str, rows) -> dict:
    """What a matrix header record holds, as the manifest lists it."""
    return {
        "kind": kind,
        "schema_version": schema,
        "trading_date": trading_date,
        "risk_free_rate": RATE,
        "risk_free_rate_bits": struct.pack("<d", RATE).hex(),
        "rows": [
            {"number": r.number, "name": r.name, "futures": len(r.futures)}
            for r in rows
        ],
    }
