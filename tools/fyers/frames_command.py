from datetime import UTC, date
from pathlib import Path

from tools.fyers.commands import FINEST_STAGES, Usage, World, masters_for
from tools.fyers.files import write_json
from tools.fyers.frames import chosen_groups, write_frames
from tools.fyers.framesdry import Look, count_changes
from tools.fyers.kept import KeptPlaces
from tools.fyers.ladder import STEPS, Step
from tools.fyers.later import LEFT_FOUND, LEFT_STAGE, Later
from tools.fyers.ownfiles import OwnFiles
from tools.fyers.rawstore import Raw
from tools.fyers.sources import load_masters

STAGES = (*FINEST_STAGES, LEFT_STAGE)
CHANGED = "candles.changed.json"
CASH_STAGE = 3
CASH_ALONE = (
    "a coarser step is written for stage 3 alone: a run would take a coarser CHAIN "
    "file, and a coarser INDEX file would add its days to a run's list"
)


def add_frames(commands) -> None:
    command = commands.add_parser(
        "frames", help="write the BAR-5 and BAR-6 day files from the kept answers"
    )
    command.add_argument(
        "--stage",
        type=int,
        choices=STAGES,
        action="append",
        help="1 to 4 as in download, 8 the stocks that left F&O; 1 to 4 without it",
    )
    command.add_argument(
        "--step",
        choices=[s.name for s in STEPS[:9]],
        default="1MIN",
        help="3MIN to 240MIN write stage 3's cash alone, before its minutes begin",
    )
    command.add_argument("--from", dest="start", type=date.fromisoformat, required=True)
    command.add_argument("--to", dest="end", type=date.fromisoformat, required=True)
    command.add_argument(
        "--futures-only",
        action="store_true",
        help="rewrite only the FUTURES day files, reading only the futures answers",
    )
    command.add_argument(
        "--underlying", action="append", help="one chain alone: ACC, M&MFIN, ..."
    )
    command.add_argument(
        "--into", help="write the files under this folder in place of FYERS_OUT"
    )
    command.add_argument(
        "--dry-run",
        action="store_true",
        help="count the chains' day files that would take another expiry, "
        "writing nothing",
    )
    command.add_argument("--out", help="FYERS_OUT: where _raw and _state live")


def left_stocks(out: Path, chosen: tuple[int, ...]) -> tuple[str, ...]:
    if LEFT_STAGE not in chosen:
        return ()
    found = out / "_state" / LEFT_FOUND
    if not found.is_file():
        raise Usage(
            f"no _state/{LEFT_FOUND}: run python -m tools.fyers topup"
            f" --stage {LEFT_STAGE} first"
        )
    return tuple(line.split()[0] for line in found.read_text().splitlines() if line)


def frame_stages(step: Step, asked: list[int] | None) -> tuple[int, ...]:
    if step == STEPS[0]:
        return tuple(sorted(set(asked or FINEST_STAGES)))
    if set(asked or (CASH_STAGE,)) != {CASH_STAGE}:
        raise Usage(CASH_ALONE)
    return (CASH_STAGE,)


def do_frames(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    into = Path(options.into) if options.into else out
    if options.start > options.end:
        raise Usage("--from must not be after --to")
    raw = Raw(out, world.codec())
    step = next(s for s in STEPS if s.name == options.step)
    chosen = frame_stages(step, options.stage)
    left = left_stocks(out, chosen)
    files = OwnFiles(world.candles())
    names = frozenset(options.underlying or ())
    later = Later(load_masters(raw)[1], left)
    if options.dry_run:
        places, masters = KeptPlaces(raw, step), masters_for(raw, out)
        groups = chosen_groups(masters, chosen, later, names, places, world.write)
        window = (options.start, options.end)
        look = Look(raw, into, step, window, files, world.write)
        world.write(count_changes(look, groups, places))
        return 0
    written = write_frames(
        raw,
        into,
        masters_for(raw, out),
        chosen,
        step,
        options.start,
        options.end,
        files.codec,
        world.write,
        options.futures_only,
        later,
        names,
        files,
    )
    if written and into == out:
        changed = {
            "by": "frames",
            "written_at": world.now().astimezone(UTC).isoformat(),
            "step": step.name,
            "stages": list(chosen),
            "from": options.start.isoformat(),
            "to": options.end.isoformat(),
            "files": written,
        }
        write_json(out / CHANGED, changed)
    done = f"{written} day files written under {into / step.name}"
    return files.told(world.write, done)
