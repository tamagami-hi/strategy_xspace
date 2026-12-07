from dataclasses import dataclass
from datetime import date
from pathlib import Path

from tools.fyers.archive import ArchiveError, ChainDay, day_paths, read_chain
from tools.fyers.candles import FLAG_PRESENT, decode
from tools.fyers.chainfile import decode_chain
from tools.fyers.ist import in_session
from tools.fyers.rawstore import Codec

TICK_PAISE = 5
SIDES = ("CE", "PE")


@dataclass(frozen=True)
class Agreement:
    compared: int
    equal: int
    within_tick: int
    apart: int
    fyers_only: int
    archive_only: int
    worst_paise: int


def minute_of(stamp_ms: int) -> int:
    return stamp_ms // 1000 // 60 * 60


def minute_closes(
    day: ChainDay,
) -> tuple[dict[int, int], dict[tuple[int, str], dict[int, int]]]:
    spot: dict[int, int] = {}
    options: dict[tuple[int, str], dict[int, int]] = {}
    for frame in sorted(day.frames, key=lambda f: f.timestamp_ms):
        minute = minute_of(frame.timestamp_ms)
        if not in_session(minute):
            continue
        if frame.spot_paise > 0:
            spot[minute] = frame.spot_paise
        for strike, call, put in zip(
            frame.strikes, frame.call_ltp, frame.put_ltp, strict=True
        ):
            for name, price in zip(SIDES, (call, put), strict=True):
                if price > 0:
                    options.setdefault((strike, name), {})[minute] = price
    return spot, options


def agreement(fyers: dict[int, int], archive: dict[int, int]) -> Agreement:
    both = sorted(set(fyers) & set(archive))
    gaps = [abs(fyers[m] - archive[m]) for m in both]
    return Agreement(
        compared=len(both),
        equal=sum(g == 0 for g in gaps),
        within_tick=sum(0 < g <= TICK_PAISE for g in gaps),
        apart=sum(g > TICK_PAISE for g in gaps),
        fyers_only=len(set(fyers) - set(archive)),
        archive_only=len(set(archive) - set(fyers)),
        worst_paise=max(gaps, default=0),
    )


def fyers_closes(path: Path, codec: Codec) -> dict[tuple, dict[int, int]]:
    header, frames = decode(path.read_bytes(), codec)
    found: dict[tuple, dict[int, int]] = {}
    for column, item in enumerate(header.instruments):
        series = {
            minute_of(f.timestamp_unix_ms): f.close[column]
            for f in frames
            if f.flags[column] & FLAG_PRESENT
            and in_session(minute_of(f.timestamp_unix_ms))
        }
        found[(item.kind, item.expiry, item.strike_paise, item.side)] = series
    return found


def chain_closes(path: Path, codec: Codec) -> tuple[str, dict[tuple, dict[int, int]]]:
    header, frames = decode_chain(path.read_bytes(), codec)
    found: dict[tuple[int, str], dict[int, int]] = {}
    for frame in frames:
        minute = minute_of(frame.timestamp_unix_ms)
        if not in_session(minute):
            continue
        for name, side in zip(SIDES, (frame.calls, frame.puts), strict=True):
            for strike, flags, close in zip(
                frame.strikes, side.flags, side.close, strict=True
            ):
                if flags & FLAG_PRESENT:
                    found.setdefault((strike, name), {})[minute] = close
    return header.expiry_date, found


def located(out: Path, segment: str, name: str, day: date, codec: Codec) -> Path | None:
    pattern = f"1MIN/{segment}/*/{name}/{day:%Y}/{day}.bin{codec.suffix}"
    found = sorted(out.glob(pattern))
    return found[0] if found else None


def fno_closes(path: Path, codec: Codec, expiry: str) -> tuple[str, dict]:
    found = {
        (strike, side): series
        for (kind, held, strike, side), series in fyers_closes(path, codec).items()
        if kind == "option" and held == expiry
    }
    return (expiry if found else ""), found


def option_closes(
    out: Path, underlying: str, day: date, expiry: str, codec: Codec
) -> tuple[str, str, dict]:
    chain_path = located(out, "CHAIN", underlying, day, codec)
    if chain_path is not None:
        held, found = chain_closes(chain_path, codec)
        return "CHAIN", held, found if held == expiry else {}
    fno_path = located(out, "FNO", underlying, day, codec)
    if fno_path is not None:
        return "FNO", *fno_closes(fno_path, codec, expiry)
    return "", "", {}


def check_day(
    out: Path,
    archive: Path,
    underlying: str,
    day: date,
    archive_codec: Codec,
    codec: Codec,
) -> dict:
    paths = day_paths(archive, underlying, day.isoformat())
    if not paths:
        raise ArchiveError(f"no archive day for {underlying} on {day}")
    days = [read_chain(path, archive_codec) for path in paths]
    if len({d.expiry for d in days}) != 1:
        raise ArchiveError(f"{underlying} on {day} has segments of different expiries")
    merged = ChainDay(
        2,
        days[0].underlying,
        days[0].expiry,
        tuple(f for d in days for f in d.frames),
        any(d.torn for d in days),
        sum(d.refused for d in days),
    )
    spot, options = minute_closes(merged)
    index_path = located(out, "INDEX", underlying, day, codec)
    source, held, fyers_options = option_closes(
        out, underlying, day, merged.expiry, codec
    )
    if index_path is None and not source:
        raise ArchiveError(f"no FYERS day for {underlying} on {day}")
    index = (
        next(iter(fyers_closes(index_path, codec).values()), {}) if index_path else {}
    )
    keys = sorted(set(options) | set(fyers_options))
    return {
        "day": day.isoformat(),
        "underlying": underlying,
        "expiry": merged.expiry,
        "fyers_expiry": held,
        "options_from": source,
        "schema": merged.schema,
        "torn": merged.torn,
        "refused_frames": merged.refused,
        "spot": agreement(index, spot).__dict__,
        "options": {
            f"{strike}{side}": agreement(
                fyers_options.get((strike, side), {}), options.get((strike, side), {})
            ).__dict__
            for strike, side in keys
        },
    }


def totals(parts: list[dict]) -> dict:
    fields = ("compared", "equal", "within_tick", "apart", "fyers_only", "archive_only")
    found = {name: sum(p[name] for p in parts) for name in fields}
    return {**found, "worst_paise": max((p["worst_paise"] for p in parts), default=0)}


def line(label: str, part: dict) -> str:
    return (
        f"{label}: {part['compared']} minutes compared, {part['equal']} equal, "
        f"{part['within_tick']} within a tick, {part['apart']} apart "
        f"(worst {part['worst_paise']} paise); FYERS only {part['fyers_only']}, "
        f"archive only {part['archive_only']}"
    )


def summary(report: dict) -> str:
    options = list(report["options"].values())
    head = f"{report['underlying']} {report['day']}, expiry {report['expiry']}"
    return "\n".join(
        [
            head,
            line("Spot", report["spot"]),
            line(f"Options ({len(options)} strike-sides)", totals(options)),
            f"Archive frames refused: {report['refused_frames']}; torn: {report['torn']}",
        ]
    )
