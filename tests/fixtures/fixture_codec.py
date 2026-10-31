"""tickvault's codec over A1's value scheme, and the two ports; generate.py imports this.

``Codec`` is given tickvault's own ``layout`` and ``writer`` modules, so this
module imports nothing of tickvault's itself. Schema-2 frames go through
``writer.encode_index_frame`` and ``IndexBinWriter``; the ports are
``_write_v1_file`` from backend/tests/test_index_frame_axis.py (lines 304-336)
for schema 1, and ``encode_index_frame`` without its ``validate()`` call for
the frames tickvault's writer would refuse. Both use tickvault's own
``layout.put_*`` primitives in tickvault's order. ``check_tickvault`` runs
before anything of tickvault's is imported: it refuses a tree whose codec or
that test file has local changes, and gives tickvault's commit.
"""

from __future__ import annotations

import struct
import subprocess
from pathlib import Path

import numpy as np

# The header rate of tickvault's own tests. This project decodes it and never uses it.
RATE = 0.052603
SIDES = {"call": 0, "put": 1}


def check_tickvault(tickvault: Path) -> str:
    def git(*args: str) -> str:
        return subprocess.run(
            ["git", "--no-optional-locks", "-C", str(tickvault), *args],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    dirty = git(
        "status",
        "--porcelain",
        "--",
        "backend/app",
        "backend/tests/test_index_frame_axis.py",
    )
    if dirty:
        raise SystemExit(
            f"tickvault's codec has local changes; refusing to run:\n{dirty}"
        )
    return git("rev-parse", "HEAD")


def header_entry(schema, trading_date, underlying, expiry, strikes=None):
    """What a header record holds, as the manifest lists it."""
    return {
        "schema_version": schema,
        "trading_date": trading_date,
        "underlying": underlying,
        "expiry_date": expiry,
        "risk_free_rate": RATE,
        "risk_free_rate_bits": struct.pack("<d", RATE).hex(),
        "strikes": strikes,
    }


class Codec:
    """tickvault's codec, plus the two ports, over the value scheme."""

    def __init__(self, layout, writer):
        self.layout = layout
        self.writer = writer
        self.prices = [c.name for c in layout.RAW_BLOCK_COLUMNS if c.is_price]
        self.quantities = [c.name for c in layout.RAW_BLOCK_COLUMNS if not c.is_price]

    def block(self, frame, side: int):
        strikes = np.asarray(frame.strikes, dtype=np.int64)
        positions = np.arange(len(frame.strikes), dtype=np.int64)
        columns = {}
        for p, name in enumerate(self.prices):
            columns[name] = strikes + 100 * frame.mark + 10 * p + side
        for q, name in enumerate(self.quantities):
            values = 1_000_000 * (q + 1) + 10_000 * frame.mark + 10 * positions + side
            columns[name] = values.astype(np.uint64)
        for cell_side, column, position in frame.zero_cells:
            if SIDES[cell_side] == side:
                columns[column][position] = 0
        return self.layout.RawBlock(columns)

    def index_frame(self, frame):
        return self.layout.IndexFrame(
            frame.ts,
            frame.seq,
            0 if frame.spot_zero else frame.spot_base + frame.mark,
            0 if frame.vix_zero else 1_234 + frame.mark,
            self.block(frame, 0),
            np.asarray(frame.strikes, dtype=np.int64),
            self.block(frame, 1),
        )

    def v2_header(self, trading_date, underlying, expiry, schema=None) -> bytes:
        header = self.layout.IndexHeader(trading_date, underlying, expiry, RATE)
        if schema is not None:
            header.schema_version = schema
        return self.writer.encode_index_header(header)

    def v2_frame(self, frame) -> bytes:
        return self.writer.encode_index_frame(self.index_frame(frame))

    def v2_frame_unchecked(self, built, tag: int | None = None) -> bytes:
        """``writer.encode_index_frame`` without ``validate()``: same calls, same order."""
        layout = self.layout
        out = bytearray()
        layout.put_u32(out, layout.TAG_DATA if tag is None else tag)
        layout.put_u64(out, built.timestamp_unix_ms)
        layout.put_u64(out, built.sequence)
        layout.put_i64(out, built.spot_price)
        layout.put_i64(out, built.vix)
        for col in layout.RAW_BLOCK_COLUMNS:
            layout.put_vec(out, built.calls.columns[col.name], col.dtype)
        layout.put_vec(out, built.strikes, layout.DT_I64)
        for col in layout.RAW_BLOCK_COLUMNS:
            layout.put_vec(out, built.puts.columns[col.name], col.dtype)
        return bytes(out)

    def v1_header(self, trading_date, underlying, expiry, strikes) -> bytes:
        """The header half of ``_write_v1_file``: the axis in the header."""
        layout = self.layout
        header = bytearray()
        layout.put_u32(header, layout.TAG_HEADER)
        layout.put_u32(header, layout.SCHEMA_VERSION_HEADER_AXIS)
        layout.put_string(header, trading_date)
        layout.put_string(header, underlying)
        layout.put_string(header, expiry)
        layout.put_f64(header, RATE)
        layout.put_vec(header, np.asarray(strikes, dtype=np.int64), layout.DT_I64)
        return bytes(header)

    def v1_frame(self, frame) -> bytes:
        """The frame half of ``_write_v1_file``: calls then puts, no strike vector."""
        layout = self.layout
        built = self.index_frame(frame)
        body = bytearray()
        layout.put_u32(body, layout.TAG_DATA)
        layout.put_u64(body, built.timestamp_unix_ms)
        layout.put_u64(body, built.sequence)
        layout.put_i64(body, built.spot_price)
        layout.put_i64(body, built.vix)
        for block in (built.calls, built.puts):
            for col in layout.RAW_BLOCK_COLUMNS:
                layout.put_vec(body, block.columns[col.name], col.dtype)
        return bytes(body)

    def framed(self, payloads) -> bytes:
        return b"".join(self.layout.frame_bytes(payload) for payload in payloads)

    def v1_file(self, path: Path, header: bytes, frames) -> bytes:
        """``_write_v1_file``, parameterised by the header and by each frame's width."""
        raw = self.framed([header] + [self.v1_frame(frame) for frame in frames])
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(raw)
        return raw

    def v2_generations(self, path: Path, header_fields, generations) -> bytes:
        """One IndexBinWriter cycle per capture generation, as tickvault's ``_generation``."""
        header = self.layout.IndexHeader(*header_fields, RATE)
        for frames in generations:
            out = self.writer.IndexBinWriter(path)
            out.open()
            out.bind_header(header)
            out.flush_header()
            for frame in frames:
                out.append_frame(self.index_frame(frame))
            out.close()
        return path.read_bytes()
