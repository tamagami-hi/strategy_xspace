"""The mini archive of A1's fixtures; generate.py imports this module.

Two schema-1 NIFTY days (one with frames narrower and wider than its header
axis, row 28), the schema change day (a schema-1 base and a schema-2 .p2 named
by tickvault's own resolver), and three schema-2 days. ``kit`` carries
generate.py's codec and helpers, so this module imports nothing of
tickvault's itself.
"""

from __future__ import annotations


def nifty_08_27(kit, nifty):
    day, expiry = "2026-08-27", "2026-09-01"
    narrow, wide = kit.axis_of(24_550, 9, 50), kit.axis_of(24_450, 13, 50)
    frames = [
        kit.Frame(kit.ist_ms(day, f"09:15:{k:02d}.250"), k, k + 1, kit.axis)
        for k in range(8)
    ]
    for k, strikes in enumerate([narrow] * 5 + [wide]):
        clock = f"09:20:{k:02d}.250"
        frames.append(
            kit.Frame(kit.ist_ms(day, clock), k, k + 9, strikes, "header_axis_mismatch")
        )
    frames += [
        kit.Frame(kit.ist_ms(day, f"09:25:{k:02d}.250"), k, k + 15, kit.axis)
        for k in range(3)
    ]
    header = kit.codec.v1_header(day, "NIFTY", expiry, kit.axis)
    raw = kit.codec.v1_file(nifty / f"{day}.bin", header, frames)
    meta = kit.header(1, day, "NIFTY", expiry, list(kit.axis))
    return [
        kit.Built(
            "archive",
            f"INDICES/NIFTY/{day}.bin.zst",
            raw,
            meta,
            kit.entries(frames),
            1 + len(frames),
        )
    ]


def nifty_08_31(kit, nifty):
    day, expiry = "2026-08-31", "2026-09-01"
    first = [
        kit.Frame(kit.ist_ms(day, f"09:15:{k:02d}.300"), k, k + 1, kit.axis)
        for k in range(4)
    ]
    first[-1].expect = "duplicate"
    base = nifty / f"{day}.bin"
    first_raw = kit.codec.v1_file(
        base, kit.codec.v1_header(day, "NIFTY", expiry, kit.axis), first
    )
    segment = kit.codec.writer.resolve_index_segment_path(base)
    if segment.name != f"{day}.p2.bin":
        raise SystemExit(f"tickvault's resolver named {segment.name}, not {day}.p2.bin")
    slid = kit.axis_of(24_550, 11, 50)
    later = [
        kit.Frame(kit.ist_ms(day, f"09:15:{k + 3:02d}.300"), k, k + 5, slid)
        for k in range(4)
    ]
    later_raw = kit.codec.v2_generations(segment, (day, "NIFTY", expiry), [later])
    return [
        kit.Built(
            "archive",
            f"INDICES/NIFTY/{day}.bin.zst",
            first_raw,
            kit.header(1, day, "NIFTY", expiry, list(kit.axis)),
            kit.entries(first),
            5,
        ),
        kit.Built(
            "archive",
            f"INDICES/NIFTY/{segment.name}.zst",
            later_raw,
            kit.header(2, day, "NIFTY", expiry),
            kit.entries(later),
            5,
        ),
    ]


def nifty_09_01(kit, nifty):
    """Expiry day: three writer generations, and every case of the one timestamp rule."""
    day = "2026-09-01"

    def at(clock, seq, mark, strikes, expect="kept", **zeros):
        return kit.Frame(kit.ist_ms(day, clock), seq, mark, strikes, expect, **zeros)

    eleven, nine, slid = (
        kit.axis,
        kit.axis_of(24_550, 9, 50),
        kit.axis_of(24_600, 11, 50),
    )
    first = [
        at("09:15:00.200", 0, 1, eleven),
        at("09:15:01.200", 1, 2, eleven, "duplicate"),
        at("09:15:01.700", 2, 3, eleven),
        at("09:15:02.300", 3, 4, eleven, "duplicate"),
        at("09:15:02.300", 4, 5, eleven),
        at("09:15:03.100", 5, 6, eleven, spot_zero=True),
        at("09:15:04.100", 6, 7, eleven, vix_zero=True),
    ]
    second = [
        at("09:15:10.150", 0, 8, nine, zero_cells=(("put", "bid", 4),)),
        at("09:15:11.150", 1, 9, nine, zero_cells=(("call", "volume", 2),)),
        at("09:15:12.150", 2, 10, nine, "duplicate"),
        at("09:15:14.150", 3, 11, nine),
        at("09:15:13.400", 4, 12, nine),
        at("09:15:12.900", 5, 13, nine),
    ]
    third = [at(f"09:15:{15 + k}.050", k, 14 + k, slid) for k in range(3)]
    raw = kit.codec.v2_generations(
        nifty / f"{day}.bin", (day, "NIFTY", day), [first, second, third]
    )
    frames = first + second + third
    meta = kit.header(2, day, "NIFTY", day)
    return [
        kit.Built(
            "archive",
            f"INDICES/NIFTY/{day}.bin.zst",
            raw,
            meta,
            kit.entries(frames),
            1 + len(frames),
        )
    ]


def single_generation(kit, folder, underlying, day, expiry, strikes, millis):
    frames = [
        kit.Frame(kit.ist_ms(day, f"09:15:{k:02d}.{millis}"), k, k + 1, strikes)
        for k in range(3)
    ]
    raw = kit.codec.v2_generations(
        folder / f"{day}.bin", (day, underlying, expiry), [frames]
    )
    meta = kit.header(2, day, underlying, expiry)
    return [
        kit.Built(
            "archive",
            f"INDICES/{underlying}/{day}.bin.zst",
            raw,
            meta,
            kit.entries(frames),
            4,
        )
    ]


def days(kit):
    """Every archive fixture file, and the days they make."""
    indices = kit.raw / "archive/INDICES"
    nifty = indices / "NIFTY"
    built = nifty_08_27(kit, nifty) + nifty_08_31(kit, nifty) + nifty_09_01(kit, nifty)
    built += single_generation(
        kit,
        nifty,
        "NIFTY",
        "2026-10-29",
        "2026-11-03",
        kit.axis_of(23_500, 101, 50),
        "500",
    )
    built += single_generation(
        kit,
        indices / "BANKNIFTY",
        "BANKNIFTY",
        "2026-09-01",
        "2026-09-29",
        kit.axis_of(54_700, 7, 100),
        "400",
    )
    grouped = {}
    for item in built:
        underlying = item.file.split("/")[1]
        date = item.file.split("/")[2][:10]
        grouped.setdefault((underlying, date), []).append(item.file)
    defs = [
        {"root": "archive", "underlying": underlying, "date": date, "segments": files}
        for (underlying, date), files in sorted(grouped.items())
    ]
    return built, defs
