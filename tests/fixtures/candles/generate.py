"""Write D73's candle fixtures with tools/fyers' own writers (plan T1).

Run from the repository root with Python 3.14, whose compression.zstd the
writers need:

    /usr/bin/python3.14 tests/fixtures/candles/generate.py \
        --tickvault /home/nethunter07/PROJECTS/market_data_dwndr

It replaces OHLC/, PATH/, RUN/, RUN_B/, RUN_CAS/, RUN_5M/, RUN_HOLD/, HYBRID/,
SIDS/, broken/ and manifest.json beside
itself and writes nothing else outside its temporary folder. OHLC/ is an OHLC
root as `frames` lays it out (1MIN/INDEX, CHAIN, FUTURES, EQUITY), days.py its
days; PATH/ is C1's NIFTY week of four-frame minutes, path_days.py its days;
RUN/ and RUN_B/ are C1's week for an ohlc run's fills, run_days.py its days;
RUN_CAS/ is C1's week whose spot ends before its chain, cas_days.py its days;
RUN_5M/ is E1 T2's 5-minute day beside a 1-minute one, bar_days.py its days;
RUN_HOLD/ is E1 T4's Monday and its Tuesday expiry, hold_days.py its days;
HYBRID/ is Q204's candle day before the archive's 2026-10-19, hybrid_days.py
its day;
SIDS/ is E4 T3's day of instruments the registry's tests name, sid_days.py its
days; broken/<case>/ is one hand-broken file each, broken_cases.py its cases. The
manifest holds what the writers' own Python decoders read back from each file
(header, stamps, flag tallies and sums; OHLC/'s under "files", PATH/'s, RUN/'s,
RUN_B/'s, RUN_CAS/'s, RUN_5M/'s, RUN_HOLD/'s, HYBRID/'s and SIDS/'s under
"path_files", "run_files", "run_b_files", "run_cas_files", "run_5m_files",
"run_hold_files", "hybrid_files" and "sid_files"), the file's
and its body's sha256, and, with --tickvault, what tickvault's scan_frames
finds in the body. Run again, it
writes the same bytes; tests/python/fyers/test_candle_fixtures.py checks
that, and under Python 3.13 checks the bodies through a plain codec.
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import shutil
import sys
import tempfile
from dataclasses import asdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
CHECKOUT = HERE.parents[2]
if str(CHECKOUT) not in sys.path:
    sys.path.insert(0, str(CHECKOUT))

from tools.fyers import candles, chainfile
from tools.fyers.dayfile import write_bytes

COMMAND = (
    "/usr/bin/python3.14 tests/fixtures/candles/generate.py "
    "--tickvault /home/nethunter07/PROJECTS/market_data_dwndr"
)
TOPS = (
    "OHLC",
    "PATH",
    "RUN",
    "RUN_B",
    "RUN_CAS",
    "RUN_5M",
    "RUN_HOLD",
    "HYBRID",
    "SIDS",
    "broken",
)
LISTS = (
    "files",
    "path_files",
    "run_files",
    "run_b_files",
    "run_cas_files",
    "run_5m_files",
    "run_hold_files",
    "hybrid_files",
    "sid_files",
)
OUTPUTS = (*TOPS, "manifest.json")
BITS = (1, 2, 4, 8, 16, 32, 64, 128)
SUMS = ("open", "high", "low", "close", "volume", "oi")


class Plain:
    suffix = ".zst"

    def compress(self, data: bytes) -> bytes:
        return data

    def decompress(self, data: bytes) -> bytes:
        return data


def sibling(name: str):
    spec = importlib.util.spec_from_file_location(
        f"candle_fixture_{name}", HERE / f"{name}.py"
    )
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def tally(cells: list[dict]) -> dict:
    return {
        "cells": len(cells),
        "flags": {str(bit): sum(1 for c in cells if c["flags"] & bit) for bit in BITS},
        "sums": {name: sum(c.get(name, 0) for c in cells) for name in SUMS},
        "greeks": {
            name: sum(c.get(name, 0.0) for c in cells) for name in candles.GREEKS
        },
    }


def side_cells(side: chainfile.Side) -> list[dict]:
    names = [name for name, _ in chainfile.SIDE_CODES]
    return [
        {name: getattr(side, name)[i] for name in names} for i in range(len(side.flags))
    ]


def chain_reading(body: bytes) -> dict:
    header, frames = chainfile.decode_chain(body, Plain())
    return {
        "schema": chainfile.CHAIN_SCHEMA_NAME,
        "version": header.schema_version,
        "header": asdict(header),
        "frames": len(frames),
        "stamps": [f.timestamp_unix_ms for f in frames],
        "tallies": {
            "spot": tally([asdict(f.spot) for f in frames]),
            "vix": tally([asdict(f.vix) for f in frames]),
            "calls": tally([c for f in frames for c in side_cells(f.calls)]),
            "puts": tally([c for f in frames for c in side_cells(f.puts)]),
        },
    }


def candle_cells(frame: candles.CandleFrame) -> list[dict]:
    names = ("flags", *candles.PRICES, *candles.COUNTS, *candles.GREEKS)
    return [
        {name: values[i] for name in names if (values := getattr(frame, name))}
        for i in range(len(frame.flags))
    ]


def candles_reading(body: bytes) -> dict:
    header, frames = candles.decode(body, Plain())
    return {
        "schema": candles.SCHEMA_NAME,
        "version": header.schema_version,
        "header": asdict(header),
        "frames": len(frames),
        "stamps": [f.timestamp_unix_ms for f in frames],
        "tallies": {"instruments": tally([c for f in frames for c in candle_cells(f)])},
    }


def tickvault_scan(body: bytes, tickvault: Path | None, scratch: Path) -> dict | None:
    if tickvault is None:
        return None
    backend = str(tickvault / "backend")
    sys.path.insert(0, backend)
    try:
        from app.bin_codec import scan
    finally:
        sys.path.remove(backend)
    plain = scratch / "body.bin"
    plain.write_bytes(body)
    found = scan.scan_frames(plain)
    return {
        "frames": found.frames,
        "first": found.first_timestamp_ms,
        "last": found.last_timestamp_ms,
        "truncated": found.truncated,
    }


def file_entry(out: Path, path: Path, codec, tickvault, scratch) -> dict:
    data = path.read_bytes()
    body = codec.decompress(data)
    chained = "/CHAIN/" in path.as_posix()
    reading = chain_reading(body) if chained else candles_reading(body)
    return {
        "path": path.relative_to(out).as_posix(),
        "bytes": len(data),
        "sha256": sha256(data),
        "body_bytes": len(body),
        "body_sha256": sha256(body),
        **reading,
        "tickvault": tickvault_scan(body, tickvault, scratch),
    }


def broken_entry(out: Path, case, codec) -> dict:
    root = out / "broken" / case.name
    path = root / f"{case.file}{codec.suffix}"
    data = codec.compress(case.body)
    if case.corrupt:
        data = data[:-1] + bytes([data[-1] ^ 0xFF])
    write_bytes(path, data)
    return {
        "case": case.name,
        "what": case.what,
        "root": root.relative_to(out).as_posix(),
        "path": path.relative_to(root).as_posix(),
        "sha256": sha256(data),
        "body_sha256": sha256(case.body),
        "expect": case.expect,
    }


def build(out: Path, codec, tickvault: Path | None = None) -> dict:
    days, broken = sibling("days"), sibling("broken_cases")
    ohlc = out / "OHLC"
    written = days.write_all(ohlc, codec)
    week = sibling("path_days").write_all(out / "PATH", codec, days)
    runs = sibling("run_days")
    run = runs.write_all(out / "RUN", codec, days, "RUN")
    run_b = runs.write_all(out / "RUN_B", codec, days, "RUN_B")
    cas = sibling("cas_days").write_all(out / "RUN_CAS", codec, days, runs)
    bars = sibling("bar_days").write_all(out / "RUN_5M", codec, days, runs)
    held = sibling("hold_days").write_all(out / "RUN_HOLD", codec, days, runs)
    seam = sibling("hybrid_days").write_all(out / "HYBRID", codec, days, runs)
    sids = sibling("sid_days").write_all(out / "SIDS", codec, days)
    skipped = days.write_skipped(ohlc, codec)
    with tempfile.TemporaryDirectory(dir=out) as scratch:
        listed = [
            [file_entry(out, p, codec, tickvault, Path(scratch)) for p in paths]
            for paths in (written, week, run, run_b, cas, bars, held, seam, sids)
        ]
    return {
        "command": COMMAND,
        **dict(zip(LISTS, listed, strict=True)),
        "skipped": [
            {
                "path": p.relative_to(out).as_posix(),
                "reason": reason,
                "sha256": sha256(p.read_bytes()),
            }
            for p, reason in skipped
        ],
        "broken": [broken_entry(out, case, codec) for case in broken.every_case(days)],
    }


def listed(manifest: dict) -> dict[str, str]:
    entries = [e for key in (*LISTS, "skipped") for e in manifest[key]]
    found = {e["path"]: e["sha256"] for e in entries}
    for case in manifest["broken"]:
        found[f"{case['root']}/{case['path']}"] = case["sha256"]
    return found


def check(tree: Path, manifest: dict) -> list[str]:
    expected = listed(manifest)
    on_disk = {
        p.relative_to(tree).as_posix()
        for top in TOPS
        for p in (tree / top).rglob("*")
        if p.is_file()
    }
    problems = [f"{p} is not in the manifest" for p in sorted(on_disk - set(expected))]
    for path, digest in sorted(expected.items()):
        file = tree / path
        if not file.is_file():
            problems.append(f"{path} is missing")
        elif sha256(file.read_bytes()) != digest:
            problems.append(f"{path} differs from the manifest")
    return problems


def zstd_codec():
    return candles.ZstdChecked()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=HERE)
    parser.add_argument("--tickvault", type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.out) as staging:
        stage = Path(staging)
        manifest = build(stage, zstd_codec(), args.tickvault)
        (stage / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n")
        problems = check(stage, manifest)
        if problems:
            raise SystemExit("\n".join(problems))
        for name in OUTPUTS:
            target = args.out / name
            if target.is_dir():
                shutil.rmtree(target)
            elif target.exists():
                target.unlink()
            shutil.move(stage / name, target)
    print(
        f"{len(manifest['files'])} days, {len(manifest['path_files'])} path-week days, "
        f"{len(manifest['run_files']) + len(manifest['run_b_files'])} run-week days, "
        f"{len(manifest['run_cas_files'])} closing-auction-week files, "
        f"{len(manifest['run_5m_files'])} five-minute-day files, "
        f"{len(manifest['run_hold_files'])} held-week files, "
        f"{len(manifest['hybrid_files'])} hybrid-seam files, "
        f"{len(manifest['sid_files'])} security-id files, "
        f"{len(manifest['skipped'])} skipped files, "
        f"{len(manifest['broken'])} broken copies in {args.out}"
    )


if __name__ == "__main__":
    main()
