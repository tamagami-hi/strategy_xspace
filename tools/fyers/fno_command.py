import gc
import re
from collections.abc import Callable
from datetime import date
from pathlib import Path
from zlib import crc32

from tools.fyers.commands import Usage, World, masters_for
from tools.fyers.fno import MINUTE, write_fno
from tools.fyers.fnobook import Place, places_of
from tools.fyers.fnorecords import Range
from tools.fyers.kept import KeptPlaces
from tools.fyers.names import roots
from tools.fyers.ownfiles import OwnFiles
from tools.fyers.rawstore import Raw

STOCK_EXCHANGES = ("NSE", "BSE")
EXCHANGES = (*STOCK_EXCHANGES, "MCX")
LEVEL = 9
PART = re.compile(r"^([1-9]\d*)/([1-9]\d*)$")


def add_fno(commands) -> None:
    command = commands.add_parser(
        "fno",
        help="write the 1MIN FNO day files, every strike and expiry and the futures "
        "of one underlying, and MCX's FUTURES (SRC-27), skipping what is up to date",
    )
    command.add_argument("--from", dest="start", type=date.fromisoformat, required=True)
    command.add_argument("--to", dest="end", type=date.fromisoformat, required=True)
    command.add_argument(
        "--exchange",
        choices=EXCHANGES,
        action="append",
        help="NSE and BSE without it; MCX only when it is asked",
    )
    command.add_argument(
        "--underlying",
        action="append",
        help="one name alone, or more than once: BANKNIFTY, RELIANCE, M&M, GOLD",
    )
    command.add_argument(
        "--part", help="1/4: the first of four shares of the work, run side by side"
    )
    command.add_argument(
        "--into", help="write the files and their records under this folder"
    )
    command.add_argument("--out", help="FYERS_OUT: where _raw and _state live")


def part_of_run(number: int, count: int) -> Callable[[str, int], bool]:
    def mine(underlying: str, year: int) -> bool:
        return (crc32(underlying.encode()) + year) % count == number - 1

    return mine


def share_of(text: str | None) -> Callable[[str, int], bool]:
    found = PART.fullmatch(text or "1/1")
    if found is None or int(found[1]) > int(found[2]):
        raise Usage(f"--part is K/N with K from 1 to N, not {text}")
    return part_of_run(int(found[1]), int(found[2]))


def chosen_from(every: list[Place], options, say: Callable[[str], None]) -> list[Place]:
    exchanges = options.exchange or STOCK_EXCHANGES
    names = options.underlying
    found = [
        place
        for place in every
        if place.exchange in exchanges and (names is None or place.name in names)
    ]
    for name in sorted(set(names or ()) - {place.name for place in found}):
        lacking = f"no contract answer is kept for {name} on {' or '.join(exchanges)}"
        if not found:
            raise Usage(lacking)
        say(lacking)
    return found


def do_fno(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    into = Path(options.into) if options.into else out
    if options.start > options.end:
        raise Usage("--from must not be after --to")
    mine = share_of(options.part)
    raw = Raw(out, world.codec())
    known = roots(masters_for(raw, out))
    files = OwnFiles(world.candles(LEVEL))
    collecting = gc.isenabled()
    gc.disable()
    try:
        places = KeptPlaces(raw, MINUTE)
        every = places_of(places.underlyings, known)
        chosen = chosen_from(every, options, world.write)
        window = Range(options.start, options.end)
        args = (raw, out, into, places, chosen, window, files.codec, world.write)
        outcome = write_fno(*args, mine=mine, files=files)
    finally:
        if collecting:
            gc.enable()
    done = (
        f"{outcome.written} day files written under {into / MINUTE.name}, "
        f"{outcome.kept} left as they were"
    )
    return files.told(world.write, done)
