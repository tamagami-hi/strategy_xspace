import json
import multiprocessing
from collections.abc import Callable
from concurrent.futures import ProcessPoolExecutor

from tools.fyers.answers import candle_times
from tools.fyers.greeks import REFUSED
from tools.fyers.rawstore import Raw

try:
    from compression import zstd
except ImportError:
    zstd = None

ZSTD_SUFFIX = ".zst"


def times_in(data: bytes, suffix: str) -> list[int]:
    if suffix == ZSTD_SUFFIX:
        data = zstd.decompress(data)
    return candle_times(json.loads(data))


def parser_pool(parsers: int) -> ProcessPoolExecutor | None:
    if parsers <= 1:
        return None
    forkserver = multiprocessing.get_context("forkserver")
    return ProcessPoolExecutor(parsers, mp_context=forkserver)


def reread(
    pool: ProcessPoolExecutor | None, raw: Raw, key: str, say: Callable[[str], None]
) -> list[int] | None:
    entry = raw.done.get(key) if pool is not None else None
    if entry is None or entry.get("s") == REFUSED:
        return None
    try:
        data = (raw.root / entry["file"]).read_bytes()
    except FileNotFoundError:
        return None
    try:
        return pool.submit(times_in, data, raw.codec.suffix).result()
    except ValueError as error:
        say(f"{key}: a parser could not read it ({error}); read in the worker")
        return None
