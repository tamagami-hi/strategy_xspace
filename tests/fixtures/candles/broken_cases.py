"""The hand-broken copies of D73's candle fixtures; generate.py imports this module.

Each case is one valid day of days.py broken once, under its own root
broken/<case>/, because the reader checks a file's header against its path.
The chain cases break NIFTY's 2026-10-29 chain (10 frames of 5 strikes) at
frame 4 unless stated; the candle cases break NIFTY's INDEX file of the same
day, or the schema-1 EQUITY day. The writers refuse most of these frames, so
their payloads are put together here from the writers' own primitives, and
each valid payload is first checked against the writer's own bytes.
``expect`` is what a reader must report: a file refused whole, by its kind,
or the frames kept and the frames refused by kind.
"""

from __future__ import annotations

from dataclasses import dataclass, replace
from datetime import date

from tools.fyers import candles, chainfile
from tools.fyers.candles import (
    COUNTS,
    FIRST_WITH_GREEKS,
    GREEKS,
    PRICES,
    TAG_DATA,
    U32,
    U64,
)
from tools.fyers.chainfile import candle_bytes, put_vec, side_bytes

FRAME = 4
CHAIN_FILE = "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin"
INDEX_FILE = "1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin"
EQUITY_FILE = "1MIN/EQUITY/NSE/2024/2024-03-27.bin"


@dataclass(frozen=True)
class Case:
    name: str
    what: str
    file: str
    body: bytes
    expect: dict
    corrupt: bool = False


def chain_raw(frame: chainfile.ChainFrame) -> bytes:
    out = bytearray(
        U32.pack(TAG_DATA)
        + U64.pack(frame.timestamp_unix_ms)
        + U64.pack(frame.sequence)
        + candle_bytes(frame.spot)
        + candle_bytes(frame.vix)
    )
    side_bytes(out, frame.calls)
    put_vec(out, frame.strikes, "q")
    side_bytes(out, frame.puts)
    return bytes(out)


def candles_raw(frame: candles.CandleFrame, version: int) -> bytes:
    greeks = GREEKS if version >= FIRST_WITH_GREEKS else ()
    out = bytearray(
        U32.pack(TAG_DATA)
        + U64.pack(frame.timestamp_unix_ms)
        + U64.pack(frame.sequence)
    )
    put_vec(out, frame.flags, "B")
    for name in PRICES:
        put_vec(out, getattr(frame, name), "q")
    for name in COUNTS:
        put_vec(out, getattr(frame, name), "Q")
    for name in greeks:
        put_vec(out, getattr(frame, name), "d")
    return bytes(out)


def body(head: bytes, payloads: list[bytes]) -> bytes:
    return candles.framed(head) + b"".join(candles.framed(p) for p in payloads)


def frames_kept(kept: int, kind: str) -> dict:
    return {"frames": kept, "refused": {kind: 1}}


def refused(kind: str) -> dict:
    return {"file": kind}


def widened(side: chainfile.Side, extra: int) -> chainfile.Side:
    pad = {name: (0.0 if code == "d" else 0) for name, code in chainfile.SIDE_CODES}
    return chainfile.Side(
        *(
            getattr(side, name) + (pad[name],) * extra
            for name, _ in chainfile.SIDE_CODES
        )
    )


def emptied(side: chainfile.Side) -> chainfile.Side:
    return chainfile.Side(*(() for _ in chainfile.SIDE_CODES))


def chain_cases(days) -> list[Case]:
    header, frames = days.overlap_chain()
    head = chainfile.header_payload(header)
    payloads = [chain_raw(f) for f in frames]
    assert payloads == [chainfile.frame_payload(f) for f in frames]
    whole = body(head, payloads)
    at = frames[FRAME]

    def frame_case(name, what, frame, kind, kept=9):
        changed = [*payloads[:FRAME], chain_raw(frame), *payloads[FRAME + 1 :]]
        return Case(
            name, what, CHAIN_FILE, body(head, changed), frames_kept(kept, kind)
        )

    def stamped(name, what, index, stamp_ms, kind):
        changed = list(payloads)
        changed[index] = chain_raw(replace(frames[index], timestamp_unix_ms=stamp_ms))
        return Case(name, what, CHAIN_FILE, body(head, changed), frames_kept(9, kind))

    def headed(name, what, new_head, kind):
        return Case(name, what, CHAIN_FILE, body(new_head, payloads), refused(kind))

    def payload_case(name, what, payload, kind, kept=9):
        changed = [*payloads[:FRAME], payload, *payloads[FRAME + 1 :]]
        return Case(
            name, what, CHAIN_FILE, body(head, changed), frames_kept(kept, kind)
        )

    minute = 60_000
    index_head, index_frames = days.overlap_index()
    index_body = body(
        candles.header_payload(index_head), [candles_raw(f, 2) for f in index_frames]
    )
    wide = tuple(2_000_000 + 5_000 * i for i in range(102))
    calls = at.calls
    return [
        Case(
            "zstd_checksum",
            "the zstd frame's content checksum has its last byte flipped",
            CHAIN_FILE,
            whole,
            refused("zstd"),
            corrupt=True,
        ),
        headed(
            "first_tag",
            "the header record's tag is 1",
            U32.pack(1) + head[4:],
            "first_tag",
        ),
        headed(
            "unknown_version",
            "the header's schema_version is 2",
            head[:4] + U32.pack(2) + head[8:],
            "unknown_version",
        ),
        Case(
            "other_schema",
            "NIFTY's candles INDEX file at the CHAIN path",
            CHAIN_FILE,
            index_body,
            refused("other_schema"),
        ),
        headed(
            "header_date",
            "the header's trading_date is 2026-10-28",
            chainfile.header_payload(replace(header, trading_date="2026-10-28")),
            "header_mismatch",
        ),
        headed(
            "header_underlying",
            "the header's underlying is BANKNIFTY",
            chainfile.header_payload(replace(header, underlying="BANKNIFTY")),
            "header_mismatch",
        ),
        headed(
            "header_exchange",
            "the header's exchange is BSE",
            chainfile.header_payload(replace(header, exchange="BSE")),
            "header_mismatch",
        ),
        Case(
            "torn_tail",
            "the body's last 3 bytes cut",
            CHAIN_FILE,
            whole[:-3],
            refused("torn_tail"),
        ),
        Case("empty", "an empty body", CHAIN_FILE, b"", refused("empty")),
        payload_case(
            "short_payload",
            "frame 4's last 8 bytes cut, its length prefix matching",
            payloads[FRAME][:-8],
            "short_payload",
        ),
        frame_case(
            "vector_length",
            "frame 4's calls.close holds 4 values, its prefix consistent",
            replace(at, calls=replace(calls, close=calls.close[:-1])),
            "vector_length",
        ),
        payload_case(
            "trailing_bytes",
            "8 bytes appended inside frame 4's length",
            payloads[FRAME] + bytes(8),
            "trailing_bytes",
        ),
        payload_case(
            "unknown_tag",
            "frame 4's tag is 7",
            U32.pack(7) + payloads[FRAME][4:],
            "unknown_tag",
        ),
        Case(
            "second_header",
            "a header record after frame 4",
            CHAIN_FILE,
            body(head, [*payloads[: FRAME + 1], head, *payloads[FRAME + 1 :]]),
            frames_kept(10, "second_header"),
        ),
        stamped(
            "stamp_repeated",
            "frame 5 repeats frame 4's stamp",
            5,
            frames[4].timestamp_unix_ms,
            "stamp_repeated",
        ),
        stamped(
            "stamp_descending",
            "frame 5's stamp is frame 2's",
            5,
            frames[2].timestamp_unix_ms,
            "stamp_descending",
        ),
        stamped(
            "off_date",
            "frame 9's stamp is 2026-10-30 09:15 IST",
            9,
            days.stamp(date(2026, 10, 30), 0) * 1000,
            "off_date",
        ),
        stamped(
            "off_minute",
            "frame 5's stamp is 30 s after frame 4's",
            5,
            frames[4].timestamp_unix_ms + minute // 2,
            "off_minute",
        ),
        frame_case(
            "flag_off_value",
            "frame 4's call at strike 1 has flags 0 and keeps its values",
            replace(
                at, calls=replace(calls, flags=(calls.flags[0], 0, *calls.flags[2:]))
            ),
            "flag_off_value",
        ),
        frame_case(
            "unknown_flag",
            "frame 4's spot candle has flags 7",
            replace(at, spot=replace(at.spot, flags=7)),
            "unknown_flag",
        ),
        frame_case(
            "axis_not_ascending",
            "frame 4's first two strikes swapped",
            replace(at, strikes=(at.strikes[1], at.strikes[0], *at.strikes[2:])),
            "axis_not_ascending",
        ),
        frame_case(
            "axis_too_wide",
            "frame 4 has 102 strikes",
            replace(
                at, strikes=wide, calls=widened(at.calls, 97), puts=widened(at.puts, 97)
            ),
            "axis_too_wide",
        ),
        frame_case(
            "axis_not_positive",
            "frame 4's first strike is 0",
            replace(at, strikes=(0, *at.strikes[1:])),
            "axis_not_positive",
        ),
        frame_case(
            "axis_empty",
            "frame 4 has no strikes",
            replace(at, strikes=(), calls=emptied(at.calls), puts=emptied(at.puts)),
            "axis_empty",
        ),
        frame_case(
            "axis_changed",
            "frame 4's strikes are each 50 points higher",
            replace(at, strikes=tuple(s + 5_000 for s in at.strikes)),
            "axis_changed",
        ),
    ]


def candle_cases(days) -> list[Case]:
    header, frames = days.overlap_index()
    head = candles.header_payload(header)
    payloads = [candles_raw(f, 2) for f in frames]
    assert payloads == [candles.frame_payload(f, 1, 2) for f in frames]
    chain_header, chain_frames = days.overlap_chain()
    chain_body = body(
        chainfile.header_payload(chain_header), [chain_raw(f) for f in chain_frames]
    )
    at = frames[FRAME]

    def frame_case(name, what, frame, kind):
        changed = [*payloads[:FRAME], candles_raw(frame, 2), *payloads[FRAME + 1 :]]
        return Case(
            name,
            what,
            INDEX_FILE,
            body(head, changed),
            frames_kept(len(frames) - 1, kind),
        )

    def headed(name, what, new_head, kind):
        return Case(name, what, INDEX_FILE, body(new_head, payloads), refused(kind))

    equity_header, equity_frames = days.equity_day(date(2024, 3, 27), range(20), 1)
    equity_payloads = [candles_raw(f, 1) for f in equity_frames]
    flags = equity_frames[FRAME].flags
    equity_payloads[FRAME] = candles_raw(
        replace(equity_frames[FRAME], flags=(flags[0] | 8, *flags[1:])), 1
    )
    return [
        Case(
            "candles_other_schema",
            "NIFTY's chain file at the INDEX path",
            INDEX_FILE,
            chain_body,
            refused("other_schema"),
        ),
        headed(
            "candles_unknown_version",
            "the header's schema_version is 3",
            head[:4] + U32.pack(3) + head[8:],
            "unknown_version",
        ),
        headed(
            "candles_header_segment",
            "the header's segment is EQUITY",
            candles.header_payload(replace(header, segment="EQUITY")),
            "header_mismatch",
        ),
        headed(
            "candles_header_name",
            "the header's name is BANKNIFTY",
            candles.header_payload(replace(header, name="BANKNIFTY")),
            "header_mismatch",
        ),
        headed(
            "candles_header_period",
            "the header's period is 2026-10-28",
            candles.header_payload(replace(header, period="2026-10-28")),
            "header_mismatch",
        ),
        frame_case(
            "candles_vector_length",
            "frame 4's close vector holds 2 values",
            replace(at, close=(at.close[0], at.close[0])),
            "vector_length",
        ),
        frame_case(
            "candles_flag_off_value",
            "frame 4's flags are 0 and its values kept",
            replace(at, flags=(0,)),
            "flag_off_value",
        ),
        Case(
            "candles_v1_unknown_flag",
            "frame 4 of a schema-1 file has flag 8 on its first instrument",
            EQUITY_FILE,
            body(candles.header_payload(equity_header), equity_payloads),
            frames_kept(len(equity_frames) - 1, "unknown_flag"),
        ),
    ]


def every_case(days) -> list[Case]:
    return [*chain_cases(days), *candle_cases(days)]
