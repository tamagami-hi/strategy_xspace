from datetime import date
from pathlib import Path

from tools.fyers.commands import (
    FINEST_STAGES,
    RUN_DATE,
    Usage,
    World,
    done_line,
    masters_for,
    started,
)
from tools.fyers.commodities import (
    COMMODITY_STAGES,
    CommodityWalk,
    expected_lines,
)
from tools.fyers.expiryday import counted_text
from tools.fyers.left_fno import LEFT_STAGES, LeftWalk, left_lines, out_of_fno
from tools.fyers.masters import MCX
from tools.fyers.rawstore import Raw
from tools.fyers.sources import load_masters, pinned
from tools.fyers.topup import (
    Span,
    TopUp,
    expected_text,
    last_day,
    without_expiry_in,
)

TOPUP_STAGES = (*FINEST_STAGES, *COMMODITY_STAGES, *LEFT_STAGES)


def topup_span(out: Path, raw: Raw, world: World, to: date | None) -> tuple[Span, dict]:
    first = pinned(out / "_state" / RUN_DATE)
    if first is None:
        raise Usage("nothing to top up: run python -m tools.fyers download first")
    last = min(last_day(world.now()), to or date.max)
    if last < first:
        raise Usage(f"--to must not be before the first day to top up, {first}")
    listed, masters = load_masters(raw)
    if listed is None or listed < last:
        raise Usage(
            f"the newest symbol masters are of {listed}, before {last}: "
            "run python -m tools.fyers masters"
        )
    return Span(first, last, world.today()), masters


def dry_lines(
    numbers: tuple[int, ...], out: Path, raw: Raw, masters: dict, span: Span
) -> list[str]:
    listed, commodity, left = parted(numbers)
    lines = expected_lines(masters, commodity, span)
    if left:
        names = out_of_fno(masters_for(raw, out), masters)
        lines += left_lines(raw, out / "_state", names, span)
    again = without_expiry_in(raw, span, lambda underlying: True)
    if again:
        lines.append(f"{counted_text(len(again))}, of all stages: asked again")
    if listed or commodity:
        return [*lines, expected_text(masters, raw, listed, span)]
    return [*lines, "Nothing was called."]


def parted(numbers: tuple[int, ...]) -> tuple[tuple[int, ...], ...]:
    return tuple(
        tuple(n for n in numbers if n in kind)
        for kind in (FINEST_STAGES, COMMODITY_STAGES, LEFT_STAGES)
    )


def do_topup(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    numbers = tuple(sorted(set(options.stage or TOPUP_STAGES)))
    listed, commodity, left = parted(numbers)
    if options.dry_run:
        raw = Raw(out, world.codec())
        span, masters = topup_span(out, raw, world, options.to)
        for line in dry_lines(numbers, out, raw, masters, span):
            world.write(line)
        return 0
    backfill, _ = started(options, world, TopUp)
    span, masters = topup_span(out, backfill.raw, world, options.to)
    if commodity and MCX not in masters:
        raise Usage(
            f"no {MCX} in the symbol masters: run python -m tools.fyers masters"
        )

    def walk_of(kind):
        return kind(
            backfill.client,
            backfill.raw,
            out,
            masters,
            backfill.say,
            workers=backfill.workers,
        )

    if listed:
        backfill.run_topup(listed, masters, span)
        backfill.say(done_line(backfill))
    if commodity:
        walk = walk_of(CommodityWalk)
        walk.run_commodities(commodity, span)
        walk.say(done_line(walk))
    if left:
        walk = walk_of(LeftWalk)
        walk.run_left(out_of_fno(masters_for(backfill.raw, out), masters), span)
        walk.say(done_line(walk))
    return 0
