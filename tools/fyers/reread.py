import json
import multiprocessing
from concurrent.futures import ProcessPoolExecutor

from tools.fyers.answers import candle_times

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
