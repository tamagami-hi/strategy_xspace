from array import array
from dataclasses import dataclass
from itertools import repeat
from math import isfinite
from operator import is_not, lt

from tools.fyers.answers import FIXED_COLUMNS, columns
from tools.fyers.candles import FLAG_OI, FLAG_PRESENT, FLAG_VOLUME, CandleError, paise
from tools.fyers.greeks import GREEK_NAMES
from tools.fyers.kept import GREEK_FLAGS, candle_rows, count, measure

CODES = "BqqqqQQddddd"
PRICES = FIXED_COLUMNS[1:5]
HELD_PRICES = 200_000
NEGATIVE_ZERO = bytes(7) + b"\x80"
NUMBERS = {int, float}
Known = bool | bytes
Row = tuple | list


@dataclass(frozen=True)
class Columns:
    stamps: array
    cells: tuple[array, ...]


class Paise(dict):
    def __missing__(self, value: float) -> int:
        if len(self) >= HELD_PRICES:
            self.clear()
        self[value] = whole = paise(value)
        return whole


PAISE = Paise()


def known_in(values: Row, kinds: set[type]) -> Known:
    if type(None) not in kinds:
        return True
    if len(kinds) == 1:
        return False
    return bytes(map(is_not, values, repeat(None)))


def counted(values: Row) -> tuple[array, Known]:
    kinds = set(map(type, values))
    if kinds <= {int, type(None)}:
        filled = values if kinds == {int} else [value or 0 for value in values]
        if min(filled) >= 0:
            return array("Q", filled), known_in(values, kinds)
    found = [count(value) for value in values]
    return array("Q", [value or 0 for value in found]), known_in(
        found, set(map(type, found))
    )


def measured(values: Row) -> tuple[array, Known]:
    kinds = set(map(type, values))
    if kinds == {float} and isfinite(sum(values)):
        found = array("d", values)
        if NEGATIVE_ZERO not in found.tobytes():
            return found, True
    if kinds <= {float, int, type(None)}:
        filled = [value or 0.0 for value in values]
        if isfinite(sum(filled)):
            return array("d", filled), known_in(values, kinds)
    found = [measure(value) for value in values]
    return array("d", [value or 0.0 for value in found]), known_in(
        found, set(map(type, found))
    )


def flags_of(size: int, known: list[tuple[int, Known]]) -> array:
    always = FLAG_PRESENT + sum(flag for flag, held in known if held is True)
    total = int.from_bytes(bytes([always]) * size)
    for flag, held in known:
        if isinstance(held, bytes):
            total += int.from_bytes(held) * flag
    return array("B", total.to_bytes(size))


def by_column(body: dict) -> Columns | None:
    named, rows = columns(body), body.get("candles")
    if type(rows) is not list or not rows or set(map(type, rows)) != {list}:
        return None
    at = {name: place for place, name in enumerate(named)}
    widths = set(map(len, rows))
    if len(at) < len(named) or len(widths) > 1 or min(widths) < len(named):
        return None
    if any(name not in at for name in FIXED_COLUMNS):
        return None
    held = list(zip(*rows, strict=True))
    stamps = held[at["timestamp"]]
    priced = [held[at[name]] for name in PRICES]
    if set(map(type, stamps)) != {int} or min(stamps) <= 0:
        return None
    if any(not set(map(type, values)) <= NUMBERS for values in priced):
        return None
    try:
        prices = [array("q", map(PAISE.__getitem__, values)) for values in priced]
    except CandleError:
        return None
    nothing = (None,) * len(rows)
    place = at.get("open_interest", len(named))
    volume, traded = counted(held[at["volume"]])
    interest, open_known = counted(held[place] if place < len(held) else nothing)
    known = [(FLAG_VOLUME, traded), (FLAG_OI, open_known)]
    greek_at = {GREEK_NAMES[n]: i for i, n in enumerate(named) if n in GREEK_NAMES}
    greeks = []
    for name, flag in GREEK_FLAGS.items():
        values, given = measured(held[greek_at[name]] if name in greek_at else nothing)
        greeks.append(values)
        known.append((flag, given))
    flags = flags_of(len(rows), known)
    return Columns(array("q", stamps), (flags, *prices, volume, interest, *greeks))


def by_row(body: dict) -> Columns:
    rows = candle_rows(body)
    held = list(zip(*rows, strict=True)) or [()] * (len(CODES) + 1)
    cells = (array(code, values) for code, values in zip(CODES, held[1:], strict=True))
    return Columns(array("q", held[0]), tuple(cells))


def in_order(found: Columns) -> Columns:
    stamps = found.stamps
    if all(map(lt, stamps, stamps[1:])):
        return found
    first: dict[int, int] = {}
    for place, stamp in enumerate(stamps):
        first.setdefault(stamp, place)
    places = [first[stamp] for stamp in sorted(first)]
    return Columns(
        array("q", sorted(first)),
        tuple(array(c.typecode, [c[place] for place in places]) for c in found.cells),
    )


def columns_of(body: dict) -> Columns:
    return in_order(by_column(body) or by_row(body))
