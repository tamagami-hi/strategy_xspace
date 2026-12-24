import struct
from dataclasses import dataclass
from decimal import Decimal, InvalidOperation

from tools.fyers.rawstore import Codec, RawError

SCHEMA_NAME = "candles"
SCHEMA_VERSION = 2
FIRST_WITH_GREEKS = 2
TAG_HEADER, TAG_DATA = 0, 1
FLAG_PRESENT, FLAG_VOLUME, FLAG_OI = 1, 2, 4
FLAG_IV, FLAG_DELTA, FLAG_GAMMA, FLAG_THETA, FLAG_VEGA = 8, 16, 32, 64, 128
ZSTD_LEVEL = 17
U32, U64, I64 = struct.Struct("<I"), struct.Struct("<Q"), struct.Struct("<q")
F64 = struct.Struct("<d")
PAISE = Decimal(100)
EXACT_BELOW = 1e12


class CandleError(Exception):
    pass


class ZstdChecked:
    suffix = ".zst"

    def __init__(self, level: int = ZSTD_LEVEL) -> None:
        try:
            from compression import zstd
        except ImportError:
            raise RawError(
                "writing candles needs Python 3.14's compression.zstd"
            ) from None
        self.module = zstd
        parameter = zstd.CompressionParameter
        self.options = {
            parameter.compression_level: level,
            parameter.checksum_flag: 1,
        }

    def compress(self, data: bytes) -> bytes:
        return self.module.compress(data, options=self.options)

    def decompress(self, data: bytes) -> bytes:
        try:
            return self.module.decompress(data)
        except self.module.ZstdError as error:
            raise ValueError(f"unreadable zstd data: {error}") from None


@dataclass(frozen=True)
class Instrument:
    symbol: str
    kind: str
    expiry: str
    strike_paise: int
    side: str


@dataclass(frozen=True)
class CandleHeader:
    timeframe: str
    period: str
    segment: str
    exchange: str
    name: str
    source: str
    instruments: tuple[Instrument, ...]
    schema_version: int = SCHEMA_VERSION


@dataclass(frozen=True)
class CandleFrame:
    timestamp_unix_ms: int
    sequence: int
    flags: tuple[int, ...]
    open: tuple[int, ...]
    high: tuple[int, ...]
    low: tuple[int, ...]
    close: tuple[int, ...]
    volume: tuple[int, ...]
    oi: tuple[int, ...]
    iv: tuple[float, ...] = ()
    delta: tuple[float, ...] = ()
    gamma: tuple[float, ...] = ()
    theta: tuple[float, ...] = ()
    vega: tuple[float, ...] = ()


PRICES = ("open", "high", "low", "close")
COUNTS = ("volume", "oi")
GREEKS = ("iv", "delta", "gamma", "theta", "vega")


def paise(value: object) -> int:
    if isinstance(value, bool) or not isinstance(value, int | float):
        raise CandleError(f"price {value!r} is not a number")
    if type(value) is float and abs(value) < EXACT_BELOW:
        whole = round(value * 100)
        if whole / 100 == value:
            return whole
    try:
        scaled = Decimal(str(value)) * PAISE
    except InvalidOperation:
        raise CandleError(f"price {value!r} is not a number") from None
    if scaled != scaled.to_integral_value():
        raise CandleError(f"price {value!r} is not a whole number of paise")
    return int(scaled)


def put_string(out: bytearray, text: str) -> None:
    raw = text.encode("utf-8")
    out += U64.pack(len(raw)) + raw


def put_vec(out: bytearray, values: tuple[int, ...], code: str) -> None:
    out += U64.pack(len(values)) + struct.pack(f"<{len(values)}{code}", *values)


def header_payload(header: CandleHeader) -> bytes:
    out = bytearray(U32.pack(TAG_HEADER) + U32.pack(header.schema_version))
    for text in (SCHEMA_NAME, header.timeframe, header.period, header.segment):
        put_string(out, text)
    for text in (header.exchange, header.name, header.source):
        put_string(out, text)
    out += U64.pack(len(header.instruments))
    for item in header.instruments:
        for text in (item.symbol, item.kind, item.expiry):
            put_string(out, text)
        out += I64.pack(item.strike_paise)
        put_string(out, item.side)
    return bytes(out)


def frame_payload(frame: CandleFrame, width: int, version: int) -> bytes:
    greeks = GREEKS if version >= FIRST_WITH_GREEKS else ()
    vectors = (frame.flags, *(getattr(frame, n) for n in PRICES + COUNTS + greeks))
    if any(len(v) != width for v in vectors):
        raise CandleError(
            f"a frame at {frame.timestamp_unix_ms} does not hold {width} instruments"
        )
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


def framed(payload: bytes) -> bytes:
    return U32.pack(len(payload)) + payload


def encode(
    header: CandleHeader, frames: tuple[CandleFrame, ...], codec: Codec
) -> bytes:
    width = len(header.instruments)
    body = framed(header_payload(header)) + b"".join(
        framed(frame_payload(frame, width, header.schema_version)) for frame in frames
    )
    return codec.compress(body)


class Reader:
    def __init__(self, data: bytes, at: int = 0) -> None:
        self.data, self.at = data, at

    def take(self, layout: struct.Struct) -> int:
        (value,) = layout.unpack_from(self.data, self.at)
        self.at += layout.size
        return value

    def string(self) -> str:
        size = self.take(U64)
        text = self.data[self.at : self.at + size].decode("utf-8")
        self.at += size
        return text

    def vec(self, code: str) -> tuple[int, ...]:
        count = self.take(U64)
        values = struct.unpack_from(f"<{count}{code}", self.data, self.at)
        self.at += struct.calcsize(f"<{count}{code}")
        return values


def records(body: bytes) -> list[bytes]:
    found, at = [], 0
    while at < len(body):
        if at + U32.size > len(body):
            raise CandleError(f"a torn length prefix at byte {at}")
        (size,) = U32.unpack_from(body, at)
        if at + U32.size + size > len(body):
            raise CandleError(f"a torn last frame at byte {at}")
        found.append(body[at + U32.size : at + U32.size + size])
        at += U32.size + size
    return found


def read_header(payload: bytes) -> CandleHeader:
    reader = Reader(payload)
    tag, version = reader.take(U32), reader.take(U32)
    name = reader.string()
    if tag != TAG_HEADER or name != SCHEMA_NAME:
        raise CandleError("the first frame is not a candles header")
    fields = [reader.string() for _ in range(6)]
    items = []
    for _ in range(reader.take(U64)):
        symbol, kind, expiry = reader.string(), reader.string(), reader.string()
        items.append(
            Instrument(symbol, kind, expiry, reader.take(I64), reader.string())
        )
    return CandleHeader(*fields, tuple(items), version)


def read_frame(payload: bytes, width: int, version: int) -> CandleFrame:
    reader = Reader(payload)
    if reader.take(U32) != TAG_DATA:
        raise CandleError("a data frame without its tag")
    stamp, sequence = reader.take(U64), reader.take(U64)
    vectors = [
        reader.vec("B"),
        *(reader.vec("q") for _ in PRICES),
        *(reader.vec("Q") for _ in COUNTS),
    ]
    if version >= FIRST_WITH_GREEKS:
        vectors += [reader.vec("d") for _ in GREEKS]
    if any(len(v) != width for v in vectors):
        raise CandleError(f"the frame at {stamp} does not hold {width} instruments")
    return CandleFrame(stamp, sequence, *vectors)


def decode(data: bytes, codec: Codec) -> tuple[CandleHeader, tuple[CandleFrame, ...]]:
    try:
        body = codec.decompress(data)
    except ValueError as error:
        raise CandleError(f"an unreadable candle file: {error}") from None
    payloads = records(body)
    if not payloads:
        raise CandleError("an empty candles file")
    header = read_header(payloads[0])
    width = len(header.instruments)
    version = header.schema_version
    return header, tuple(read_frame(p, width, version) for p in payloads[1:])
