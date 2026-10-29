"""The hand-broken copies of A1's fixtures; generate.py imports this module.

Each case is the valid NIFTY day 2026-09-02 (expiry 2026-09-08) of ten
frames of five strikes, broken once, at frame 4 unless stated, under its own root
broken/<case>/, because the reader checks a file's header against its path.
``kit`` carries generate.py's codec and helpers, so this module imports
nothing of tickvault's itself.
"""

from __future__ import annotations

DATE = "2026-09-02"
EXPIRY = "2026-09-08"
FILE = f"INDICES/NIFTY/{DATE}.bin.zst"
NOT_READ = "not_read"


def axis(kit) -> list[int]:
    return kit.axis_of(24_500, 5, 50)


def base(kit) -> list:
    return [
        kit.Frame(kit.ist_ms(DATE, f"09:15:{k:02d}.100"), k, k + 1, axis(kit))
        for k in range(10)
    ]


def entries(frames, expect=None) -> list[dict]:
    return [frame.entry(k + 1, expect=expect) for k, frame in enumerate(frames)]


def header_record_entry(ordinal: int) -> dict:
    return {"ordinal": ordinal, "tag": 0, "expect": "unexpected_header"}


def v2_header(kit, trading_date=DATE, underlying="NIFTY", schema=None):
    payload = kit.codec.v2_header(trading_date, underlying, EXPIRY, schema=schema)
    meta = kit.header(2 if schema is None else schema, trading_date, underlying, EXPIRY)
    return payload, meta


def one_file(kit, case, payloads, frames, meta, **extra):
    raw = kit.codec.framed(payloads)
    records = extra.pop("records", len(payloads))
    return kit.Built(f"broken/{case}", FILE, raw, meta, frames, records, **extra)


def frame_four(kit, case, expect, edit=None, unchecked=None):
    """A valid day whose fourth frame is replaced by its broken form."""
    header, meta = v2_header(kit)
    frames = base(kit)
    frames[3].expect = expect
    if edit is not None:
        edit(frames[3])
    payloads = [header] + [kit.codec.v2_frame(f) for f in frames[:3]]
    built = kit.codec.index_frame(frames[3])
    payloads.append(
        unchecked(built) if unchecked else kit.codec.v2_frame_unchecked(built)
    )
    payloads += [kit.codec.v2_frame(f) for f in frames[4:]]
    return [one_file(kit, case, payloads, entries(frames), meta)]


def axis_edit(strikes):
    def edit(frame):
        frame.strikes = strikes(list(frame.strikes))

    return edit


def vector_length(kit, case):
    def short_column(built):
        built.puts.columns["ohlc_close"] = built.puts.columns["ohlc_close"][:-1]
        return kit.codec.v2_frame_unchecked(built)

    return frame_four(kit, case, "vector_length_mismatch", unchecked=short_column)


def axis_unsorted(kit, case):
    def edit(frame):
        frame.strikes = list(reversed(frame.strikes))
        frame.ts = kit.ist_ms(DATE, "09:15:02.600")

    return frame_four(kit, case, "axis_not_ascending", edit)


def axis_duplicate(kit, case):
    def repeat(strikes):
        strikes[3] = strikes[2]
        return strikes

    return frame_four(kit, case, "axis_not_ascending", axis_edit(repeat))


def axis_empty(kit, case):
    return frame_four(kit, case, "axis_empty", axis_edit(lambda strikes: []))


def axis_too_wide(kit, case):
    wide = kit.axis_of(22_000, 102, 50)
    return frame_four(kit, case, "axis_too_wide", axis_edit(lambda strikes: wide))


def axis_not_positive(kit, case):
    return frame_four(kit, case, "axis_not_positive", axis_edit(lambda s: [0] + s[1:]))


def short_payload(kit, case):
    return frame_four(
        kit,
        case,
        "short_payload",
        unchecked=lambda b: kit.codec.v2_frame_unchecked(b)[:-8],
    )


def trailing_bytes(kit, case):
    return frame_four(
        kit,
        case,
        "trailing_bytes",
        unchecked=lambda b: kit.codec.v2_frame_unchecked(b) + bytes(8),
    )


def unknown_tag(kit, case):
    files = frame_four(
        kit,
        case,
        "unknown_tag",
        unchecked=lambda b: kit.codec.v2_frame_unchecked(b, tag=7),
    )
    files[0].frames[3]["tag"] = 7
    return files


def second_header(kit, case):
    header, meta = v2_header(kit)
    frames = base(kit)
    payloads = [header] + [kit.codec.v2_frame(f) for f in frames[:4]] + [header]
    payloads += [kit.codec.v2_frame(f) for f in frames[4:]]
    listed = [f.entry(k + 1) for k, f in enumerate(frames[:4])] + [
        header_record_entry(5)
    ]
    listed += [f.entry(k + 6) for k, f in enumerate(frames[4:])]
    return [one_file(kit, case, payloads, listed, meta)]


def off_date(kit, case):
    header, meta = v2_header(kit)
    frames = base(kit)
    frames[3].ts = kit.ist_ms("2026-09-03", "00:00:00.500")
    frames[3].expect = "off_date"
    payloads = [header] + [kit.codec.v2_frame(f) for f in frames]
    return [one_file(kit, case, payloads, entries(frames), meta)]


def torn_payload(kit, case):
    header, meta = v2_header(kit)
    frames = base(kit)
    payloads = [header] + [kit.codec.v2_frame(f) for f in frames]
    whole = kit.codec.framed(payloads)
    last = 4 + len(payloads[-1])
    torn = {
        "offset": len(whole) - last,
        "declared_len": len(payloads[-1]),
        "available": last - 100,
    }
    built = one_file(
        kit, case, payloads, entries(frames[:9]), meta, records=10, torn_tail=torn
    )
    built.raw = whole[:-100]
    return [built]


def torn_prefix(kit, case):
    header, meta = v2_header(kit)
    frames = base(kit)
    payloads = [header] + [kit.codec.v2_frame(f) for f in frames]
    whole = kit.codec.framed(payloads)
    torn = {"offset": len(whole), "declared_len": None, "available": 2}
    built = one_file(kit, case, payloads, entries(frames), meta, torn_tail=torn)
    built.raw = whole + len(payloads[-1]).to_bytes(4, "little")[:2]
    return [built]


def zstd_truncated(kit, case):
    header, meta = v2_header(kit)
    frames = base(kit)
    payloads = [header] + [kit.codec.v2_frame(f) for f in frames]
    return [
        one_file(
            kit,
            case,
            payloads,
            entries(frames, NOT_READ),
            meta,
            records=None,
            file_error="read",
            cut_compressed=True,
        )
    ]


def no_header(kit, case):
    frames = base(kit)
    payloads = [kit.codec.v2_frame(f) for f in frames]
    return [
        one_file(
            kit, case, payloads, entries(frames, NOT_READ), None, file_error="no_header"
        )
    ]


def refused_header(kit, case, error, **header):
    payload, meta = v2_header(kit, **header)
    frames = base(kit)
    payloads = [payload] + [kit.codec.v2_frame(f) for f in frames]
    return [
        one_file(kit, case, payloads, entries(frames, NOT_READ), meta, file_error=error)
    ]


def unknown_schema(kit, case):
    return refused_header(kit, case, "unknown_schema", schema=3)


def date_mismatch(kit, case):
    return refused_header(kit, case, "header_mismatch", trading_date="2026-09-01")


def underlying_mismatch(kit, case):
    return refused_header(kit, case, "header_mismatch", underlying="BANKNIFTY")


def v1_header_axis(kit, case):
    descending = list(reversed(axis(kit)))
    frames = base(kit)
    payloads = [kit.codec.v1_header(DATE, "NIFTY", EXPIRY, descending)]
    payloads += [kit.codec.v1_frame(f) for f in frames]
    meta = kit.header(1, DATE, "NIFTY", EXPIRY, descending)
    return [
        one_file(
            kit,
            case,
            payloads,
            entries(frames, NOT_READ),
            meta,
            file_error="bad_header_axis",
        )
    ]


def segments_disagree(kit, case):
    frames = base(kit)
    folder = kit.raw / f"broken/{case}/INDICES/NIFTY"
    first = folder / f"{DATE}.bin"
    first_raw = kit.codec.v1_file(
        first, kit.codec.v1_header(DATE, "NIFTY", EXPIRY, axis(kit)), frames[:5]
    )
    second = kit.codec.writer.resolve_index_segment_path(first)
    if second.name != f"{DATE}.p2.bin":
        raise SystemExit(f"tickvault's resolver named {second.name}, not {DATE}.p2.bin")
    later = [kit.Frame(f.ts, k, f.mark, f.strikes) for k, f in enumerate(frames[5:])]
    second_raw = kit.codec.v2_generations(
        second, (DATE, "NIFTY", "2026-09-15"), [later]
    )
    return [
        kit.Built(
            f"broken/{case}",
            FILE,
            first_raw,
            kit.header(1, DATE, "NIFTY", EXPIRY, axis(kit)),
            entries(frames[:5]),
            6,
        ),
        kit.Built(
            f"broken/{case}",
            f"INDICES/NIFTY/{second.name}.zst",
            second_raw,
            kit.header(2, DATE, "NIFTY", "2026-09-15"),
            entries(later),
            6,
        ),
    ]


CASES = [
    (
        "vector_length",
        vector_length,
        "puts.ohlc_close holds N - 1 values; the length prefix is consistent",
    ),
    (
        "axis_unsorted",
        axis_unsorted,
        "frame 4's strikes descend, in the same second as frame 3",
    ),
    ("axis_duplicate", axis_duplicate, "frame 4 repeats one strike"),
    ("axis_empty", axis_empty, "frame 4 has N = 0"),
    ("axis_too_wide", axis_too_wide, "frame 4 has N = 102"),
    ("axis_not_positive", axis_not_positive, "frame 4's first strike is 0"),
    (
        "short_payload",
        short_payload,
        "frame 4's last 8 bytes cut, its length prefix matching",
    ),
    ("trailing_bytes", trailing_bytes, "8 bytes appended inside frame 4's length"),
    ("unknown_tag", unknown_tag, "frame 4's tag is 7"),
    ("second_header", second_header, "a header record after frame 4"),
    ("off_date", off_date, "frame 4's timestamp is 2026-09-03 00:00:00.500 IST"),
    ("torn_payload", torn_payload, "the raw file's last 100 bytes cut"),
    ("torn_prefix", torn_prefix, "2 bytes of a length prefix appended"),
    ("zstd_truncated", zstd_truncated, "the .zst cut to half its length"),
    ("no_header", no_header, "the header record removed"),
    ("unknown_schema", unknown_schema, "the header's schema is 3"),
    (
        "date_mismatch",
        date_mismatch,
        "the header's trading_date is 2026-09-01 in a file named 2026-09-02",
    ),
    (
        "underlying_mismatch",
        underlying_mismatch,
        "a BANKNIFTY header under INDICES/NIFTY/",
    ),
    ("v1_header_axis", v1_header_axis, "a schema-1 header axis that descends"),
    (
        "segments_disagree",
        segments_disagree,
        "a schema-1 base and its resolver-named schema-2 .p2 name different expiries",
    ),
]


def cases(kit) -> list[dict]:
    built = []
    for case, make, description in CASES:
        files = make(kit, case)
        day = {
            "root": f"broken/{case}",
            "underlying": "NIFTY",
            "date": DATE,
            "segments": [f.file for f in files],
        }
        if case == "segments_disagree":
            day["day_error"] = "segments_disagree"
        built.append(
            {
                "case": case,
                "root": f"broken/{case}",
                "break": description,
                "files": files,
                "day": day,
            }
        )
    return built
