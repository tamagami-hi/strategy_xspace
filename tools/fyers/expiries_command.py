from datetime import date
from pathlib import Path

from tools.fyers.commands import Usage, World, masters_for
from tools.fyers.expiries import EXPIRY, write_expiries
from tools.fyers.groups import CHAIN, groups
from tools.fyers.kept import KeptPlaces
from tools.fyers.ladder import STEPS
from tools.fyers.ownfiles import OwnFiles
from tools.fyers.rawstore import Raw

UNDERLYINGS = ("NIFTY", "SENSEX")
FIRST_STAGE = 1
MINUTE = STEPS[0]


def add_expiries(commands) -> None:
    command = commands.add_parser(
        "expiries",
        help="write the 1MIN chain day files of every expiry of NIFTY and SENSEX "
        "beyond the nearest one (SRC-26), skipping what is up to date",
    )
    command.add_argument(
        "--underlying", action="append", help="NIFTY or SENSEX; both without it"
    )
    command.add_argument("--from", dest="start", type=date.fromisoformat, required=True)
    command.add_argument("--to", dest="end", type=date.fromisoformat, required=True)
    command.add_argument(
        "--into", help="write the files under this folder in place of FYERS_OUT"
    )
    command.add_argument("--out", help="FYERS_OUT: where _raw and _state live")


def do_expiries(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    into = Path(options.into) if options.into else out
    chosen = options.underlying or UNDERLYINGS
    for name in chosen:
        if name not in UNDERLYINGS:
            raise Usage(
                f"every expiry is kept for {' and '.join(UNDERLYINGS)} alone "
                f"(SRC-26), not {name}"
            )
    if options.start > options.end:
        raise Usage("--from must not be after --to")
    raw = Raw(out, world.codec())
    places = KeptPlaces(raw, MINUTE)
    files, written = OwnFiles(world.candles()), 0
    for group in groups(masters_for(raw, out), (FIRST_STAGE,)):
        if group.segment != CHAIN or group.name not in chosen:
            continue
        index = [item for _, item in group.selected(places)]
        window = (options.start, options.end)
        args = (raw, into, group, index, MINUTE, window, files.codec, world.write)
        written += write_expiries(*args, files=files).written
    done = f"{written} day files written under {into / MINUTE.name / EXPIRY}"
    return files.told(world.write, done)
