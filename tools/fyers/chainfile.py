import struct
from dataclasses import dataclass
from itertools import pairwise

from tools.fyers.candles import (
    COUNTS,
    FLAG_DELTA,
    FLAG_GAMMA,
    FLAG_IV,
    FLAG_OI,
    FLAG_PRESENT,
    FLAG_THETA,
    FLAG_VEGA,
    FLAG_VOLUME,
    GREEKS,
    I64,
    PRICES,
    TAG_DATA,
    TAG_HEADER,
    U32,
    U64,
    CandleError,
    Reader,
    framed,
    put_string,
    put_vec,
    records,
)
from tools.fyers.rawstore import Codec

CHAIN_SCHEMA_NAME = "candle-chain"
CHAIN_SCHEMA_VERSION = 1
MAX_STRIKES = 101
U8 = struct.Struct("<B")
SIDE_CODES = (
    ("flags", "B"),
    *((name, "q") for name in PRICES),
    *((name, "Q") for name in COUNTS),
    *((name, "d") for name in GREEKS),
)
VALUE_FLAGS = (
    *((name, FLAG_PRESENT) for name in PRICES),
    ("volume", FLAG_VOLUME),
    ("oi", FLAG_OI),
    ("iv", FLAG_IV),
    ("delta", FLAG_DELTA),
    ("gamma", FLAG_GAMMA),
    ("theta", FLAG_THETA),
    ("vega", FLAG_VEGA),
)
CANDLE_VALUES = VALUE_FLAGS[: len(PRICES) + 1]


@dataclass(frozen=True)
class ChainHeader:
    timeframe: str
    trading_date: str
    exchange: str
    underlying: str
    expiry_date: str
    source: str
    spot_symbol: str
    vix_symbol: str
    atm_strike_paise: int
    schema_version: int = CHAIN_SCHEMA_VERSION


@dataclass(frozen=True)
class Candle:
    flags: int
    open: int
    high: int
    low: int
    close: int
    volume: int


@dataclass(frozen=True)
class Side:
    flags: tuple[int, ...]
    open: tuple[int, ...]
    high: tuple[int, ...]
    low: tuple[int, ...]
    close: tuple[int, ...]
    volume: tuple[int, ...]
    oi: tuple[int, ...]
    iv: tuple[float, ...]
    delta: tuple[float, ...]
    gamma: tuple[float, ...]
    theta: tuple[float, ...]
    vega: tuple[float, ...]


@dataclass(frozen=True)
class ChainFrame:
    timestamp_unix_ms: int
    sequence: int
    spot: Candle
    vix: Candle
    calls: Side
    strikes: tuple[int, ...]
    puts: Side


def check_axis(frame: ChainFrame) -> None:
    strikes, stamp = frame.strikes, frame.timestamp_unix_ms
    if not strikes:
        raise CandleError(f"the frame at {stamp} carries no strikes")
    if len(strikes) > MAX_STRIKES:
        raise CandleError(
            f"the frame at {stamp} carries {len(strikes)} strikes,"
            f" above the {MAX_STRIKES} maximum"
        )
    if strikes[0] <= 0:
        raise CandleError(f"the frame at {stamp} has a strike that is not positive")
    if any(b <= a for a, b in pairwise(strikes)):
        raise CandleError(f"the frame at {stamp} has strikes not strictly ascending")
    for side in (frame.calls, frame.puts):
        if any(len(getattr(side, name)) != len(strikes) for name, _ in SIDE_CODES):
            raise CandleError(
                f"a side of the frame at {stamp} does not hold {len(strikes)} strikes"
            )


def unknown_carried(flags: tuple[int, ...], held: list[tuple[tuple, int]]) -> bool:
    return any(
        value != 0 and not known & flag
        for values, flag in held
        for known, value in zip(flags, values, strict=True)
    )


def check_unknowns(frame: ChainFrame) -> None:
    cells = [
        ((c.flags,), [((getattr(c, name),), flag) for name, flag in CANDLE_VALUES])
        for c in (frame.spot, frame.vix)
    ] + [
        (side.flags, [(getattr(side, name), flag) for name, flag in VALUE_FLAGS])
        for side in (frame.calls, frame.puts)
    ]
    if any(unknown_carried(flags, held) for flags, held in cells):
        raise CandleError(
            f"the frame at {frame.timestamp_unix_ms} carries a value its flag says"
            " is unknown"
        )


def header_payload(header: ChainHeader) -> bytes:
    out = bytearray(U32.pack(TAG_HEADER) + U32.pack(header.schema_version))
    for text in (
        CHAIN_SCHEMA_NAME,
        header.timeframe,
        header.trading_date,
        header.exchange,
        header.underlying,
        header.expiry_date,
        header.source,
        header.spot_symbol,
        header.vix_symbol,
    ):
        put_string(out, text)
    out += I64.pack(header.atm_strike_paise)
    return bytes(out)


def candle_bytes(candle: Candle) -> bytes:
    prices = (candle.open, candle.high, candle.low, candle.close)
    return (
        U8.pack(candle.flags)
        + b"".join(I64.pack(p) for p in prices)
        + U64.pack(candle.volume)
    )


def side_bytes(out: bytearray, side: Side) -> None:
    for name, code in SIDE_CODES:
        put_vec(out, getattr(side, name), code)


def frame_payload(frame: ChainFrame) -> bytes:
    check_axis(frame)
    check_unknowns(frame)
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


def encode_chain(
    header: ChainHeader, frames: tuple[ChainFrame, ...], codec: Codec
) -> bytes:
    body = framed(header_payload(header)) + b"".join(
        framed(frame_payload(frame)) for frame in frames
    )
    return codec.compress(body)


def read_header(payload: bytes) -> ChainHeader:
    reader = Reader(payload)
    tag, version = reader.take(U32), reader.take(U32)
    if tag != TAG_HEADER or reader.string() != CHAIN_SCHEMA_NAME:
        raise CandleError("the first frame is not a candle-chain header")
    if version != CHAIN_SCHEMA_VERSION:
        raise CandleError(f"a candle-chain file of unknown schema version {version}")
    texts = [reader.string() for _ in range(8)]
    return ChainHeader(*texts, reader.take(I64), version)


def read_candle(reader: Reader) -> Candle:
    flags = reader.take(U8)
    prices = [reader.take(I64) for _ in PRICES]
    return Candle(flags, *prices, reader.take(U64))


def read_side(reader: Reader) -> Side:
    return Side(*(reader.vec(code) for _, code in SIDE_CODES))


def read_frame(payload: bytes) -> ChainFrame:
    reader = Reader(payload)
    if reader.take(U32) != TAG_DATA:
        raise CandleError("a data frame without its tag")
    stamp, sequence = reader.take(U64), reader.take(U64)
    spot, vix = read_candle(reader), read_candle(reader)
    calls, strikes, puts = read_side(reader), reader.vec("q"), read_side(reader)
    if reader.at != len(payload):
        raise CandleError(f"the frame at {stamp} has bytes after its last vector")
    frame = ChainFrame(stamp, sequence, spot, vix, calls, strikes, puts)
    check_axis(frame)
    return frame


def chain_records(data: bytes, codec: Codec) -> list[bytes]:
    try:
        payloads = records(codec.decompress(data))
    except ValueError as error:
        raise CandleError(f"an unreadable candle-chain file: {error}") from None
    if not payloads:
        raise CandleError("an empty candle-chain file")
    return payloads


def chain_header(data: bytes, codec: Codec) -> ChainHeader:
    return read_header(chain_records(data, codec)[0])


def decode_chain(
    data: bytes, codec: Codec
) -> tuple[ChainHeader, tuple[ChainFrame, ...]]:
    payloads = chain_records(data, codec)
    header = read_header(payloads[0])
    return header, tuple(read_frame(p) for p in payloads[1:])
