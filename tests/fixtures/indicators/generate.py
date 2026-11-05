"""Write the indicator fixtures: expected values from TA-Lib, once (B5).

Run from the repository root:

    uv run --no-project --python 3.13 --with TA-Lib==0.6.8 --with numpy==2.5.1 \
        python tests/fixtures/indicators/generate.py

Prices are paise. A row's `nan` is an indicator that is not yet known.

Where TA-Lib's alignment agrees with the strategy spec's section 8, its output
is written as it stands: SMA, EMA, WMA, RSI, BBANDS and STOCH (matype 0).

Where it differs, the definition in section 8 wins, and:

- ATR: TA-Lib has no true range for its first bar, so it starts one bar late
  and seeds on the second to the (n + 1)-th. Section 8 gives the first bar
  H - L. One bar is prepended whose close lies inside the first bar's range, so
  TA-Lib's first true range is that H - L; its ATR, shifted back one bar, is
  section 8's. The values are still TA-Lib's.
- MACD: TA-Lib starts the slow EMA at the fast one's offset. `.line` is written
  from TA-Lib's own EMA of each length, and `.signal` from its EMA of `.line`.
- ADX: TA-Lib sums the first n - 1 values of TR, +DM and -DM and takes one
  Wilder step, where section 8 sums the first n. `directional` below is the
  recurrence written from section 8; run with TA-Lib's seed it must reproduce
  TA-Lib's PLUS_DI, MINUS_DI and ADX (asserted), and only the seed then changes.
"""

from __future__ import annotations

import hashlib
import json
import math
import platform
import random
from pathlib import Path

import numpy
import talib

HERE = Path(__file__).resolve().parent
COMMAND = (
    "uv run --no-project --python 3.13 --with TA-Lib==0.6.8 --with numpy==2.5.1 "
    "python tests/fixtures/indicators/generate.py"
)
SEED = 20261104
BARS = 160
BAR_SECONDS = 300
FIRST_CLOSE = 2_500_000
MATCH_TOLERANCE = 1e-9


def make_bars() -> list[dict[str, int]]:
    rng = random.Random(SEED)
    close = FIRST_CLOSE
    bars = []
    for index in range(BARS):
        opened = close + rng.randint(-400, 400)
        close = opened + rng.randint(-2500, 2500)
        bars.append(
            {
                "end": BAR_SECONDS * (index + 1),
                "open": opened,
                "high": max(opened, close) + rng.randint(0, 1500),
                "low": min(opened, close) - rng.randint(0, 1500),
                "close": close,
                "volume": rng.randint(1000, 90000),
            }
        )
    return bars


def column(bars: list[dict[str, int]], name: str) -> numpy.ndarray:
    return numpy.array([bar[name] for bar in bars], dtype=float)


def true_range(high, low, close, index: int) -> float:
    return max(
        high[index] - low[index],
        abs(high[index] - close[index - 1]),
        abs(low[index] - close[index - 1]),
    )


def directional_moves(high, low, index: int) -> tuple[float, float]:
    up = high[index] - high[index - 1]
    down = low[index - 1] - low[index]
    plus = up if up > down and up > 0 else 0.0
    minus = down if down > up and down > 0 else 0.0
    return plus, minus


def directional(high, low, close, period: int, seed: str):
    count = len(close)
    moves = [(0.0, 0.0)] + [directional_moves(high, low, i) for i in range(1, count)]
    ranges = [0.0] + [true_range(high, low, close, i) for i in range(1, count)]
    plus_di, minus_di, adx = (numpy.full(count, math.nan) for _ in range(3))
    summed = period if seed == "section8" else period - 1
    smoothed_plus = sum(move[0] for move in moves[1 : summed + 1])
    smoothed_minus = sum(move[1] for move in moves[1 : summed + 1])
    smoothed_range = sum(ranges[1 : summed + 1])
    values = []
    average = math.nan
    for index in range(period, count):
        if index > summed:
            smoothed_plus += moves[index][0] - smoothed_plus / period
            smoothed_minus += moves[index][1] - smoothed_minus / period
            smoothed_range += ranges[index] - smoothed_range / period
        plus_di[index] = 100.0 * smoothed_plus / smoothed_range
        minus_di[index] = 100.0 * smoothed_minus / smoothed_range
        spread = abs(plus_di[index] - minus_di[index])
        value = 100.0 * spread / (plus_di[index] + minus_di[index])
        values.append(value)
        if len(values) == period:
            average = sum(values) / period
            adx[index] = average
        elif len(values) > period:
            average = (average * (period - 1) + value) / period
            adx[index] = average
    return plus_di, minus_di, adx


def adx_rows(high, low, close, period: int):
    plus_di, minus_di, adx = directional(high, low, close, period, "talib")
    oracle = (
        talib.PLUS_DI(high, low, close, period),
        talib.MINUS_DI(high, low, close, period),
        talib.ADX(high, low, close, period),
    )
    for mine, theirs in zip((plus_di, minus_di, adx), oracle):
        assert numpy.array_equal(numpy.isnan(mine), numpy.isnan(theirs))
        assert numpy.nanmax(numpy.abs(mine - theirs)) < MATCH_TOLERANCE
    return directional(high, low, close, period, "section8")


def atr_rows(high, low, close, period: int):
    first = numpy.array([close[0]])
    prepended = talib.ATR(
        numpy.concatenate((first, high)),
        numpy.concatenate((first, low)),
        numpy.concatenate((first, close)),
        period,
    )
    return (prepended[1:],)


def macd_rows(close, fast: int, slow: int, signal: int):
    line = talib.EMA(close, fast) - talib.EMA(close, slow)
    smoothed = numpy.full(len(close), math.nan)
    smoothed[slow - 1 :] = talib.EMA(line[slow - 1 :], signal)
    return line, smoothed, line - smoothed


def text_of(value: float) -> str:
    return "nan" if math.isnan(value) else repr(float(value))


def write_rows(name: str, header: str, columns, source: str, files: dict) -> None:
    lines = [header]
    lines += [",".join(text_of(value) for value in row) for row in zip(*columns)]
    write_file(name, "\n".join(lines) + "\n", source, files)


def write_file(name: str, text: str, source: str, files: dict) -> None:
    (HERE / name).write_text(text)
    digest = hashlib.sha256(text.encode()).hexdigest()
    files[name] = {"source": source, "sha256": digest}


def write_bars(bars, files: dict) -> None:
    names = ["end", "open", "high", "low", "close", "volume"]
    lines = [",".join(names)]
    lines += [",".join(str(bar[name]) for name in names) for bar in bars]
    write_file("bars.csv", "\n".join(lines) + "\n", f"random.Random({SEED})", files)


def main() -> None:
    files: dict = {}
    bars = make_bars()
    write_bars(bars, files)
    high, low, close = (column(bars, name) for name in ("high", "low", "close"))
    for period in (5, 20):
        for name, function in (
            ("sma", talib.SMA),
            ("ema", talib.EMA),
            ("wma", talib.WMA),
        ):
            write_rows(
                f"{name}_{period}.csv",
                "value",
                (function(close, period),),
                f"TA-Lib {name.upper()}",
                files,
            )
    for period in (5, 14):
        write_rows(
            f"rsi_{period}.csv",
            "value",
            (talib.RSI(close, period),),
            "TA-Lib RSI",
            files,
        )
        write_rows(
            f"atr_{period}.csv",
            "value",
            atr_rows(high, low, close, period),
            "TA-Lib ATR over one prepended bar, shifted back",
            files,
        )
        write_rows(
            f"adx_{period}.csv",
            "plus_di,minus_di,adx",
            adx_rows(high, low, close, period),
            "section 8's seed on a recurrence asserted equal to TA-Lib's under its own seed",
            files,
        )
    for period, width in ((20, 2.0), (5, 1.5)):
        upper, middle, lower = talib.BBANDS(
            close, timeperiod=period, nbdevup=width, nbdevdn=width, matype=0
        )
        write_rows(
            f"bollinger_{period}_{width}.csv",
            "mid,upper,lower",
            (middle, upper, lower),
            "TA-Lib BBANDS, matype 0",
            files,
        )
    for k_period, k_smooth, d_period in ((14, 3, 3), (5, 3, 2)):
        slow_k, slow_d = talib.STOCH(
            high,
            low,
            close,
            fastk_period=k_period,
            slowk_period=k_smooth,
            slowk_matype=0,
            slowd_period=d_period,
            slowd_matype=0,
        )
        write_rows(
            f"stoch_{k_period}_{k_smooth}_{d_period}.csv",
            "k,d",
            (slow_k, slow_d),
            "TA-Lib STOCH, matype 0",
            files,
        )
    for fast, slow, signal in ((12, 26, 9), (3, 6, 2)):
        write_rows(
            f"macd_{fast}_{slow}_{signal}.csv",
            "line,signal,hist",
            macd_rows(close, fast, slow, signal),
            "TA-Lib EMA of each length, composed as section 8 defines",
            files,
        )
    manifest = {
        "command": COMMAND,
        "python": platform.python_version(),
        "talib_wrapper": talib.__version__,
        "talib_c": talib.__ta_version__.decode().split(" ")[0],
        "numpy": numpy.__version__,
        "seed": SEED,
        "bars": BARS,
        "files": files,
    }
    (HERE / "manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n"
    )


if __name__ == "__main__":
    main()
