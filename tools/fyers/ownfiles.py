import struct
from collections.abc import Callable, Iterable, Iterator
from pathlib import Path

from tools.fyers.candles import SCHEMA_NAME, TAG_HEADER, U32, Reader
from tools.fyers.chainfile import CHAIN_SCHEMA_NAME
from tools.fyers.dayfile import SOURCE, write_bytes
from tools.fyers.rawstore import Codec

OTHER_SOURCE = 7
TEXTS_TO_SOURCE = 6
SCHEMAS = (SCHEMA_NAME, CHAIN_SCHEMA_NAME)
UNREAD = "its source cannot be read"


def source_of(body: bytes) -> str | None:
    reader = Reader(body, U32.size)
    try:
        tag, _ = reader.take(U32), reader.take(U32)
        if tag != TAG_HEADER or reader.string() not in SCHEMAS:
            return None
        return [reader.string() for _ in range(TEXTS_TO_SOURCE)][-1]
    except (struct.error, UnicodeDecodeError):
        return None


class OwnFiles:
    def __init__(self, codec: Codec, own: Iterable[str] = (SOURCE,)) -> None:
        self.codec, self.own = codec, frozenset(own)
        self.left: dict[tuple[Path, str], list[str]] = {}

    def why_left(self, path: Path) -> str | None:
        if not path.exists():
            return None
        try:
            source = source_of(self.codec.decompress(path.read_bytes()))
        except ValueError:
            source = None
        if source in self.own:
            return None
        why = UNREAD if source is None else f"its source is {source!r}"
        self.leave(path, why)
        return why

    def leave(self, path: Path, why: str) -> None:
        names = self.left.setdefault((path.parent, why), [])
        if path.name not in names:
            names.append(path.name)

    def is_own(self, path: Path) -> bool:
        return path.exists() and self.why_left(path) is None

    def write(self, path: Path, data: bytes) -> bool:
        if self.why_left(path) is not None:
            return False
        write_bytes(path, data)
        return True

    def remove(self, path: Path) -> bool:
        if not self.is_own(path):
            return False
        path.unlink()
        return True

    def lines(self) -> Iterator[str]:
        end = f".bin{self.codec.suffix}"
        for (folder, why), names in sorted(self.left.items()):
            found = ", ".join(name.removesuffix(end) for name in sorted(names))
            yield f"left as it is, {why}: {folder}: {found}"

    def told(self, say: Callable[[str], None], text: str) -> int:
        for line in self.lines():
            say(line)
        count = sum(map(len, self.left.values()))
        say(f"{text}; {count} left as they are, of another source" if count else text)
        return OTHER_SOURCE if count else 0
