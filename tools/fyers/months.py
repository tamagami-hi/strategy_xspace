from pathlib import Path

from tools.fyers.candles import CandleHeader, Instrument, encode
from tools.fyers.commands import World, masters_for
from tools.fyers.dailyfetch import SPOT_STAGES
from tools.fyers.daybars import SPOTS, Bars, Say, faults, prices
from tools.fyers.dayfile import frames_of
from tools.fyers.groups import Group, groups
from tools.fyers.ist import day_start, ist_day
from tools.fyers.kept import Kept, kept_items, readable_rows
from tools.fyers.ladder import STEPS
from tools.fyers.masters import Master
from tools.fyers.ownfiles import OwnFiles
from tools.fyers.rawstore import Raw, relative

MONTH = next(step for step in STEPS if step.name == "1MONTH")
FROM_MONTHS = "fyers 1M"


def add_months(commands) -> None:
    command = commands.add_parser(
        "months",
        help="write the 1MONTH year files of the indices and stocks, "
        "for the months before their days and minutes begin",
    )
    command.add_argument(
        "--into", help="write the files under this folder in place of FYERS_OUT"
    )
    command.add_argument("--out", help="FYERS_OUT: where _raw and _state live")


def month_bars(raw: Raw, items: list[Kept], say: Say) -> Bars:
    found: Bars = {}
    for item in items:
        for row in readable_rows(raw, item, say) or []:
            month = ist_day(row[0]).replace(day=1)
            if faults(row[1:]):
                say(
                    f"{item.symbol} {month:%Y-%m}: FYERS' monthly bar"
                    f" {prices(row[1:])} is impossible; left out as unknown"
                )
                continue
            found.setdefault(item.symbol, {}).setdefault(month, row[1:])
    return found


def write_group(out: Path, group: Group, bars: Bars, files: OwnFiles) -> int:
    codec, written = files.codec, 0
    years = sorted({month.year for held in bars.values() for month in held})
    for year in years:
        table = {
            symbol: {day_start(m): cell for m, cell in held.items() if m.year == year}
            for symbol, held in bars.items()
        }
        order = sorted(symbol for symbol, held in table.items() if held)
        header = CandleHeader(
            MONTH.name,
            str(year),
            group.segment,
            group.exchange,
            group.name,
            FROM_MONTHS,
            tuple(Instrument(symbol, group.kind, "", 0, "") for symbol in order),
        )
        parts = (MONTH.name, group.segment, group.exchange, group.folder, str(year))
        place = relative("/".join(p for p in parts if p), f".bin{codec.suffix}")
        frames = frames_of({symbol: table[symbol] for symbol in order}, order)
        written += files.write(out / place, encode(header, frames, codec))
    return written


def write_months(
    raw: Raw, out: Path, masters: dict[str, Master], files: OwnFiles, say: Say
) -> int:
    by_symbol: dict[str, list[Kept]] = {}
    for item in kept_items(raw, MONTH):
        if item.endpoint == "history":
            by_symbol.setdefault(item.symbol, []).append(item)
    written = 0
    for group in groups(masters, SPOT_STAGES):
        if group.segment not in SPOTS:
            continue
        mine = [k for s in sorted(group.symbols) for k in by_symbol.get(s, [])]
        written += write_group(out, group, month_bars(raw, mine, say), files)
    return written


def do_months(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    into = Path(options.into) if options.into else out
    raw = Raw(out, world.codec())
    masters = masters_for(raw, out)
    files = OwnFiles(world.candles(), (FROM_MONTHS,))
    written = write_months(raw, into, masters, files, world.write)
    done = f"{written} year files written under {into / MONTH.name}"
    return files.told(world.write, done)
