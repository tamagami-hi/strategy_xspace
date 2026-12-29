from datetime import date
from pathlib import Path

from tools.fyers.commands import RUN_DATE, Usage, World, masters_for
from tools.fyers.expiryday import ONE_DAY, without_expiry_day
from tools.fyers.rawstore import Raw
from tools.fyers.sources import load_masters, pinned
from tools.fyers.unconverted import (
    Search,
    names_from,
    report,
    report_early,
    save_list,
)

UNCONVERTED = 6


def add_unconverted(commands) -> None:
    command = commands.add_parser(
        "unconverted",
        help="name each raw answer that holds a candle and is in no day file, by "
        "kind, with the command that writes it, and each expired contract asked before "
        f"FYERS had its expiry day; exit {UNCONVERTED} when there is one",
    )
    command.add_argument(
        "--into",
        action="append",
        default=[],
        help="a folder of day files and records not yet moved into FYERS_OUT",
    )
    command.add_argument("--list", help="save every one of them in this file")
    command.add_argument("--out", help="FYERS_OUT: where _raw and _state live")


def do_unconverted(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    folders = [Path(folder) for folder in options.into]
    for folder in folders:
        if not folder.is_dir():
            raise Usage(f"{folder} is not a folder")
    raw = Raw(out, world.codec())
    names = names_from(masters_for(raw, out), load_masters(raw)[1], out)
    search = Search(raw, [*folders, out], names, world.candles())
    search.look()
    begun = pinned(out / "_state" / RUN_DATE)
    first = date.min if begun is None else begun - ONE_DAY
    early = without_expiry_day(raw, first, date.max, lambda underlying: True)
    if options.list:
        save_list(search, early, Path(options.list))
    found = [report(search, world.write), report_early(early, world.write)]
    return UNCONVERTED if any(found) else 0
