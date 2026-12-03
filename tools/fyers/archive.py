import re
import struct
from dataclasses import dataclass
from pathlib import Path

from tools.fyers.rawstore import Codec

U32, U64, I64, F64 = (struct.Struct(f) for f in ("<I", "<Q", "<q", "<d"))
SIDE_COLUMNS = 15
SEGMENT = re.compile(
    r"^(?P<day>\d{4}-\d{2}-\d{2})(?:\.p(?P<part>\d+))?\.bin(?:\.zst)?$"
)


class ArchiveError(Exception):
    pass


@dataclass(frozen=True)
class ChainFrame:
    timestamp_ms: int
    spot_paise: int
    strikes: tuple[int, ...]
    call_ltp: tuple[int, ...]
    put_ltp: tuple[int, ...]


@dataclass(frozen=True)
class ChainDay:
    schema: int
    underlying: str
    expiry: str
    frames: tuple[ChainFrame, ...]
    torn: bool
    refused: int = 0


class Cursor:
    def __init__(self, data: bytes) -> None:
        self.data, self.at = data, 0

    def take(self, layout: struct.Struct) -> int | float:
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
        self.at += 8 * count
        return values

    def skip_vec(self) -> int:
        count = self.take(U64)
        self.at += 8 * count
        return count


def payloads(body: bytes) -> tuple[list[bytes], bool]:
    found, at = [], 0
    while at + U32.size <= len(body):
        (size,) = U32.unpack_from(body, at)
        if at + U32.size + size > len(body):
            return found, True
        found.append(body[at + U32.size : at + U32.size + size])
        at += U32.size + size
    return found, at != len(body)


def side(cursor: Cursor) -> tuple[int, ...]:
    ltp = cursor.vec("q")
    lengths = [cursor.skip_vec() for _ in range(SIDE_COLUMNS - 1)]
    if any(n != len(ltp) for n in lengths):
        raise ArchiveError("a side whose columns differ in length")
    return ltp


def chain_frame(payload: bytes) -> ChainFrame | None:
    cursor = Cursor(payload)
    if cursor.take(U32) != 1:
        return None
    stamp, _, spot, _ = (
        cursor.take(U64),
        cursor.take(U64),
        cursor.take(I64),
        cursor.take(I64),
    )
    calls = side(cursor)
    strikes = cursor.vec("q")
    puts = side(cursor)
    if not len(calls) == len(strikes) == len(puts):
        raise ArchiveError("a frame whose vectors differ from its strike axis")
    return ChainFrame(stamp, spot, strikes, calls, puts)


def frames_of(found: list[bytes]) -> tuple[tuple[ChainFrame, ...], int]:
    kept, refused = [], 0
    for payload in found:
        try:
            frame = chain_frame(payload)
        except (ArchiveError, struct.error):
            refused += 1
            continue
        if frame is not None:
            kept.append(frame)
    return tuple(kept), refused


def read_chain(path: Path, codec: Codec) -> ChainDay:
    data = path.read_bytes()
    try:
        body = codec.decompress(data) if path.name.endswith(".zst") else data
    except ValueError as error:
        raise ArchiveError(f"{path.name} is unreadable: {error}") from None
    found, torn = payloads(body)
    if not found:
        raise ArchiveError(f"{path.name} holds no header")
    header = Cursor(found[0])
    if header.take(U32) != 0:
        raise ArchiveError(f"{path.name} does not start with a header")
    schema = header.take(U32)
    if schema != 2:
        raise ArchiveError(
            f"{path.name} is schema {schema}: its axis is untrusted (row 28), not compared"
        )
    header.string()
    underlying, expiry = header.string(), header.string()
    frames, refused = frames_of(found[1:])
    return ChainDay(schema, underlying, expiry, frames, torn, refused)


def day_paths(root: Path, underlying: str, day: str) -> list[Path]:
    folder = root / "INDICES" / underlying
    matched = []
    for path in folder.iterdir() if folder.is_dir() else []:
        found = SEGMENT.fullmatch(path.name)
        if found and found["day"] == day and not path.name.startswith("."):
            matched.append((int(found["part"] or 1), path))
    return [path for _, path in sorted(matched)]
