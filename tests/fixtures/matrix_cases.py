"""The hand-broken copies of B1's matrix fixtures; generate.py imports this module.

Each case is a STOCKS day, 2026-10-29, of two stocks (M&M with three futures,
ZYDUSLIFE with two) and six frames, broken once, at the fourth frame unless
stated, under its own root matrix_broken/<case>/, because the reader checks a
file's header against its path. One case is an INDICES_FnO day. ``kit``
carries generate.py's helpers and matrix_days.build's codec, so this module
imports nothing of tickvault's itself.
"""

from __future__ import annotations

from matrix_codec import INDEX_FNO, STOCKS, MatrixFrame, Row, header_entry
from matrix_days import DATE, INDEX_ROWS, NOT_READ, STOCK_ROWS

BROKEN = "matrix_broken"
BROKEN_ROWS = (STOCK_ROWS["M&M"], STOCK_ROWS["ZYDUSLIFE"])


def base_frames(kit, rows=BROKEN_ROWS) -> list:
    return [
        MatrixFrame(kit.ist_ms(DATE, f"09:15:{k:02d}.100"), k, k + 1, rows)
        for k in range(6)
    ]


def one_file(kit, case, kind, payloads, entries, meta, **extra):
    raw = kit.mcodec.framed(payloads)
    records = extra.pop("records", len(payloads))
    file = f"{kind}/{DATE}.bin.zst"
    return kit.Built(f"{BROKEN}/{case}", file, raw, meta, entries, records, **extra)


def listed(frames, expect=None) -> list:
    return [frame.entry(k + 1, expect=expect) for k, frame in enumerate(frames)]


def header_of(kit, kind=STOCKS, rows=BROKEN_ROWS, trading_date=DATE, schema=None):
    codec = kit.mcodec
    header = codec.header(kind, trading_date, rows, schema)
    meta = header_entry(kind, 1 if schema is None else schema, trading_date, rows)
    return codec.header_bytes(kind, header), meta


def frame_four(kit, case, expect, broken, edit=None):
    """A valid day whose fourth frame is replaced by its broken form."""
    codec = kit.mcodec
    payload, meta = header_of(kit)
    frames = base_frames(kit)
    frames[3].expect = expect
    if edit is not None:
        edit(frames[3])
    payloads = [payload] + [codec.frame_bytes(STOCKS, f) for f in frames[:3]]
    payloads.append(broken(frames[3]))
    payloads += [codec.frame_bytes(STOCKS, f) for f in frames[4:]]
    return [one_file(kit, case, STOCKS, payloads, listed(frames), meta)]


def unchecked(kit, tag=None, cut=0, pad=0, short_vector=False):
    def encode(frame):
        payload = kit.mcodec.frame_unchecked(STOCKS, frame, tag, short_vector)
        return (payload[:-cut] if cut else payload) + bytes(pad)

    return encode


def short_payload(kit, case):
    return frame_four(kit, case, "short_payload", unchecked(kit, cut=8))


def vector_length(kit, case):
    return frame_four(
        kit, case, "vector_length_mismatch", unchecked(kit, short_vector=True)
    )


def header_axis(kit, case):
    def wider(frame):
        frame.rows = BROKEN_ROWS + (STOCK_ROWS["RELIANCE"],)

    return frame_four(kit, case, "header_axis_mismatch", unchecked(kit), wider)


def depth_levels(kit, case):
    def four_levels(frame):
        frame.depth_levels = 4

    return frame_four(kit, case, "depth_levels", unchecked(kit), four_levels)


def trailing_bytes(kit, case):
    return frame_four(kit, case, "trailing_bytes", unchecked(kit, pad=8))


def unknown_tag(kit, case):
    files = frame_four(kit, case, "unknown_tag", unchecked(kit, tag=7))
    files[0].frames[3]["tag"] = 7
    return files


def off_date(kit, case):
    def next_day(frame):
        frame.ts = kit.ist_ms("2026-10-30", "00:00:00.500")

    def valid(frame):
        return kit.mcodec.frame_bytes(STOCKS, frame)

    return frame_four(kit, case, "off_date", valid, next_day)


def second_header(kit, case):
    codec = kit.mcodec
    payload, meta = header_of(kit)
    frames = base_frames(kit)
    payloads = (
        [payload] + [codec.frame_bytes(STOCKS, f) for f in frames[:4]] + [payload]
    )
    payloads += [codec.frame_bytes(STOCKS, f) for f in frames[4:]]
    entries = [f.entry(k + 1) for k, f in enumerate(frames[:4])]
    entries.append({"ordinal": 5, "tag": 0, "expect": "unexpected_header"})
    entries += [f.entry(k + 6) for k, f in enumerate(frames[4:])]
    return [one_file(kit, case, STOCKS, payloads, entries, meta)]


def torn_payload(kit, case):
    codec = kit.mcodec
    payload, meta = header_of(kit)
    frames = base_frames(kit)
    payloads = [payload] + [codec.frame_bytes(STOCKS, f) for f in frames]
    whole = codec.framed(payloads)
    last = 4 + len(payloads[-1])
    torn = {
        "offset": len(whole) - last,
        "declared_len": len(payloads[-1]),
        "available": last - 100,
    }
    item = one_file(
        kit, case, STOCKS, payloads, listed(frames[:5]), meta, records=6, torn_tail=torn
    )
    item.raw = whole[:-100]
    return [item]


def whole_file_refused(
    kit, case, error, kind=STOCKS, rows=BROKEN_ROWS, header=True, **fields
):
    """A day refused at its file: its frames are written and never read."""
    codec = kit.mcodec
    payload, meta = header_of(kit, kind, rows, **fields)
    frames = base_frames(kit, rows)
    payloads = ([payload] if header else []) + [
        codec.frame_bytes(kind, f) for f in frames
    ]
    extra = {"file_error": error}
    if error == "read":
        extra |= {"records": None, "cut_compressed": True}
    meta = meta if header else None
    return [
        one_file(kit, case, kind, payloads, listed(frames, NOT_READ), meta, **extra)
    ]


def with_futures(row: Row, futures: tuple) -> Row:
    return Row(
        row.number, row.name, row.second_name, row.spot_token, row.lot_size, futures
    )


def four_futures(row: Row) -> Row:
    token, _, lot = row.futures[0]
    return with_futures(row, row.futures + ((token + 9, "2027-02-23", lot),))


def zstd_truncated(kit, case):
    return whole_file_refused(kit, case, "read")


def no_header(kit, case):
    return whole_file_refused(kit, case, "no_header", header=False)


def unknown_schema(kit, case):
    return whole_file_refused(kit, case, "unknown_schema", schema=2)


def date_mismatch(kit, case):
    return whole_file_refused(kit, case, "header_mismatch", trading_date="2026-10-28")


def too_many_futures(kit, case):
    rows = (four_futures(BROKEN_ROWS[0]), BROKEN_ROWS[1])
    return whole_file_refused(kit, case, "bad_header", rows=rows)


def bad_expiry(kit, case):
    first = BROKEN_ROWS[0]
    token, _, lot = first.futures[0]
    months = ((token, "2026-11-31", lot),) + first.futures[1:]
    rows = (with_futures(first, months), BROKEN_ROWS[1])
    return whole_file_refused(kit, case, "bad_header", rows=rows)


def index_fno_futures(kit, case):
    rows = (four_futures(INDEX_ROWS[0]), INDEX_ROWS[1])
    return whole_file_refused(kit, case, "bad_header", INDEX_FNO, rows)


CASES = [
    (
        "short_payload",
        short_payload,
        "frame 4's last 8 bytes cut, its length prefix matching",
    ),
    (
        "vector_length",
        vector_length,
        "fut_far's depth level 5 ask_orders holds N - 1 values",
    ),
    ("header_axis", header_axis, "frame 4 holds 3 rows behind a header of 2"),
    ("depth_levels", depth_levels, "every leg of frame 4 has 4 depth levels"),
    ("trailing_bytes", trailing_bytes, "8 bytes appended inside frame 4's length"),
    ("unknown_tag", unknown_tag, "frame 4's tag is 7"),
    ("off_date", off_date, "frame 4's timestamp is 2026-10-30 00:00:00.500 IST"),
    ("second_header", second_header, "a header record after frame 4"),
    ("torn_payload", torn_payload, "the raw file's last 100 bytes cut"),
    ("zstd_truncated", zstd_truncated, "the .zst cut to half its length"),
    ("no_header", no_header, "the header record removed"),
    ("unknown_schema", unknown_schema, "the header's schema is 2"),
    (
        "date_mismatch",
        date_mismatch,
        "a trading_date of 2026-10-28 in a file named 2026-10-29",
    ),
    ("too_many_futures", too_many_futures, "M&M's row lists 4 futures"),
    ("bad_expiry", bad_expiry, "M&M's current future expires on 2026-11-31"),
    (
        "index_fno_futures",
        index_fno_futures,
        "an INDICES_FnO header whose NIFTY row lists 4 futures",
    ),
]


def cases(kit) -> tuple[list, list, list]:
    """Every broken file, the day each makes, and what was broken."""
    probe = base_frames(kit)[0]
    if kit.mcodec.frame_unchecked(STOCKS, probe) != kit.mcodec.frame_bytes(
        STOCKS, probe
    ):
        raise SystemExit(
            "the unchecked port no longer matches tickvault's encode_stock_frame"
        )
    files, days, listed_cases = [], [], []
    for case, make, description in CASES:
        made = make(kit, case)
        files += made
        root = f"{BROKEN}/{case}"
        kind = made[0].file.split("/")[0]
        segments = [f.file for f in made]
        days.append({"root": root, "kind": kind, "date": DATE, "segments": segments})
        listed_cases.append({"case": case, "root": root, "break": description})
    return files, days, listed_cases
