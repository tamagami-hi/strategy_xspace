"""Write the spike() fixture: SPEC-9's profile, level and scores, worked in numpy (D38).

Run from the repository root:

    uv run --no-project --python 3.13 --with numpy==2.5.1 \
        python -I tests/fixtures/spike/generate.py

The inputs are drawn once from a seeded generator and written into spike.json
beside the expected values, so the Rust test reads the same numbers and never
regenerates them. Prices are paise; a second is an IST second of the day
(33300 is 09:15:00, the first session minute's start).

SPEC-9, as computed here, independently of ssp-core:

- A minute m covers [33300 + 60 m, 33300 + 60 m + 60); its value is the last
  known sample in it, unknown when it has none. A minute's move is
  |ln(x_m / x_(m-1))|, unknown unless both minutes are known.
- The earlier sessions (SPEC-15 point 5): the DAYS most recent before today
  that hold a known move at every minute they share with today's session,
  whatever their own length. An untrusted day (every value null in the table)
  and a day with one unknown shared minute are passed over, reaching further
  back; a shorter session counts over its own minutes.
- The profile: at each minute the mean of those sessions' moves, known only
  when every one of them has a move there; ln of it is fitted by least
  squares (numpy.linalg.lstsq) on 1 and cos, sin(2 pi k m / T), k = 1..3, T
  today's session's minutes, a minute with an unknown or zero mean left out.
  s(m) is exp of the fit at every minute of today's session.
- profile_full is the same fit over the DAYS most recent sessions of today's
  length alone, the profile before SPEC-15, which must not change.
- The level L at t: today's moves over the profile's, summed over the minutes
  completed by t whose move is known.
- The window's minutes are those whose start lies in [t - w, t).
- up = ln(x_t / lowest) / (L * sqrt(sum s(m)^2)) and down = ln(highest / x_t)
  over the same, lowest and highest over the known samples in [t - w, t);
  every score is unknown before t reaches 33300 + settle.
"""

from __future__ import annotations

import hashlib
import json
import platform
from pathlib import Path

import numpy

HERE = Path(__file__).resolve().parent
COMMAND = (
    "uv run --no-project --python 3.13 --with numpy==2.5.1 "
    "python -I tests/fixtures/spike/generate.py"
)
OPEN = 33_300
MINUTE = 60
MINUTES = 375
HARMONICS = 3
DAYS = 3
WINDOW = 300
SETTLE = 600
TODAY_SECONDS = 3_600
SEED = 20261129
FLAT_MINUTE = 200
GAP_MINUTE = 100
SHORT_MINUTES = 300
SESSIONS = (
    ("2026-10-12", "full"),
    ("2026-10-13", "full"),
    ("2026-10-14", "gap"),
    ("2026-10-15", "untrusted"),
    ("2026-10-16", "short"),
    ("2026-10-19", "full"),
)
TODAY_GAP_MINUTE = 20
SPIKE_FROM = 2_100
SPIKE_SECONDS = 120
SPIKE_RISE = 0.04
CHECK_EVERY = 5


def u_shape(m: numpy.ndarray) -> numpy.ndarray:
    centred = (m - MINUTES / 2) / (MINUTES / 2)
    return 0.0006 * (1 + 2.5 * centred**2)


def earlier_sessions(rng: numpy.random.Generator) -> list[dict]:
    sessions = []
    for day, (date, kind) in enumerate(SESSIONS):
        steps = rng.normal(0.0, u_shape(numpy.arange(MINUTES)) * (1 + 0.2 * day))
        drawn = numpy.rint(20_000 * numpy.exp(numpy.cumsum(steps))).astype(int).tolist()
        drawn[FLAT_MINUTE] = drawn[FLAT_MINUTE - 1]
        values: list[int | None] = list(drawn)
        if kind == "gap":
            values[GAP_MINUTE] = None
        if kind == "untrusted":
            values = [None] * MINUTES
        if kind == "short":
            values = values[:SHORT_MINUTES]
        sessions.append({"date": date, "kind": kind, "values": values})
    return sessions


def complete(values: list) -> bool:
    shared = values[:MINUTES]
    return bool(numpy.all(numpy.isfinite(moves(shared)[1:])))


def counted(sessions: list[dict], full_only: bool = False) -> list[dict]:
    chosen = [
        session
        for session in reversed(sessions)
        if complete(session["values"]) and (len(session["values"]) == MINUTES or not full_only)
    ]
    return list(reversed(chosen[:DAYS]))


def today_samples(rng: numpy.random.Generator) -> list[list]:
    seconds = numpy.arange(OPEN, OPEN + TODAY_SECONDS)
    minutes = (seconds - OPEN) // MINUTE
    steps = rng.normal(0.0, 0.00012 * (1 + 1.5 * (minutes < 10)), len(seconds))
    rise = numpy.zeros(len(seconds))
    rise[SPIKE_FROM : SPIKE_FROM + SPIKE_SECONDS] = SPIKE_RISE / SPIKE_SECONDS
    values = numpy.rint(21_000 * numpy.exp(numpy.cumsum(steps + rise))).astype(int)
    samples = []
    for index, (second, value) in enumerate(zip(seconds.tolist(), values.tolist())):
        if minutes[index] == TODAY_GAP_MINUTE or index % 97 == 5:
            continue
        samples.append([second, None if index % 211 == 7 else value])
    return samples


def moves(values: list) -> numpy.ndarray:
    held = numpy.array([numpy.nan if v is None else float(v) for v in values])
    found = numpy.full(len(held), numpy.nan)
    found[1:] = numpy.abs(numpy.log(held[1:] / held[:-1]))
    return found


def design(minutes: numpy.ndarray) -> numpy.ndarray:
    columns = [numpy.ones(len(minutes))]
    for k in range(1, HARMONICS + 1):
        angle = 2 * numpy.pi * k * minutes / MINUTES
        columns.extend([numpy.cos(angle), numpy.sin(angle)])
    return numpy.column_stack(columns)


def padded(values: list) -> numpy.ndarray:
    found = numpy.full(MINUTES, numpy.nan)
    shared = moves(values[:MINUTES])
    found[: len(shared)] = shared
    return found


def profile(sessions: list[dict]) -> numpy.ndarray:
    mean = numpy.vstack([padded(day["values"]) for day in sessions]).mean(axis=0)
    used = numpy.isfinite(mean) & (mean > 0)
    minutes = numpy.arange(MINUTES)
    beta, *_ = numpy.linalg.lstsq(design(minutes[used]), numpy.log(mean[used]), rcond=None)
    return numpy.exp(design(minutes) @ beta)


def minute_values(samples: list[list]) -> list:
    values: list = [None] * MINUTES
    for second, value in samples:
        if value is not None:
            values[(second - OPEN) // MINUTE] = value
    return values


def scores(samples: list[list], shape: numpy.ndarray) -> list[dict]:
    today = minute_values(samples)
    moved = moves(today)
    found = []
    near = range(OPEN + SPIKE_FROM - 30, OPEN + SPIKE_FROM + SPIKE_SECONDS + 300)
    for index, (second, value) in enumerate(samples):
        if index % CHECK_EVERY and second not in near:
            continue
        completed = (second - OPEN) // MINUTE
        counted = [m for m in range(1, completed) if numpy.isfinite(moved[m])]
        level = sum(moved[m] for m in counted) / sum(shape[m] for m in counted) if counted else None
        starts = OPEN + MINUTE * numpy.arange(MINUTES)
        inside = (starts >= second - WINDOW) & (starts < second)
        spread = float(numpy.sqrt(numpy.sum(shape[inside] ** 2)))
        window = [v for s, v in samples if second - WINDOW <= s < second and v is not None]
        settled = second >= OPEN + SETTLE
        known = settled and level is not None and value is not None and window and spread > 0
        up = down = None
        if known:
            up = float(numpy.log(value / min(window)) / (level * spread))
            down = float(numpy.log(max(window) / value) / (level * spread))
        found.append(
            {
                "second": second,
                "level": None if level is None else float(level),
                "up": up,
                "down": down,
            }
        )
    return found


def main() -> None:
    rng = numpy.random.default_rng(SEED)
    sessions = earlier_sessions(rng)
    samples = today_samples(rng)
    chosen = counted(sessions)
    shape = profile(chosen)
    full = counted(sessions, full_only=True)
    expected = {
        "about": __doc__.strip().splitlines()[0],
        "series": "atm_straddle",
        "open": OPEN,
        "minutes": MINUTES,
        "window_seconds": WINDOW,
        "days": DAYS,
        "settle_seconds": SETTLE,
        "today_date": "2026-10-20",
        "earlier": sessions,
        "counted": [session["date"] for session in chosen],
        "today": samples,
        "today_minutes": minute_values(samples),
        "profile": shape.tolist(),
        "counted_full": [session["date"] for session in full],
        "profile_full": profile(full).tolist(),
        "scores": scores(samples, shape),
    }
    text = json.dumps(expected, separators=(",", ":")) + "\n"
    (HERE / "spike.json").write_text(text)
    manifest = {
        "command": COMMAND,
        "python": platform.python_version(),
        "numpy": numpy.__version__,
        "seed": SEED,
        "files": {"spike.json": hashlib.sha256(text.encode()).hexdigest()},
    }
    (HERE / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
