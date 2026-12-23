from datetime import date
from pathlib import Path

from tools.fyers.commands import (
    FINEST_STAGES,
    RUN_DATE,
    Usage,
    World,
    done_line,
    started,
)
from tools.fyers.commodities import COMMODITY_STAGES, CommodityWalk, expected_lines
from tools.fyers.masters import MCX
from tools.fyers.rawstore import Raw
from tools.fyers.sources import load_masters, pinned
from tools.fyers.topup import Span, TopUp, expected_text, last_day

TOPUP_STAGES = (*FINEST_STAGES, *COMMODITY_STAGES)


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


def do_topup(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    numbers = tuple(sorted(set(options.stage or TOPUP_STAGES)))
    listed = tuple(n for n in numbers if n in FINEST_STAGES)
    commodity = tuple(n for n in numbers if n in COMMODITY_STAGES)
    if options.dry_run:
        raw = Raw(out, world.codec())
        span, masters = topup_span(out, raw, world, options.to)
        for line in expected_lines(masters, commodity, span):
            world.write(line)
        world.write(expected_text(masters, raw, listed, span))
        return 0
    backfill, _ = started(options, world, TopUp)
    span, masters = topup_span(out, backfill.raw, world, options.to)
    if commodity and MCX not in masters:
        raise Usage(
            f"no {MCX} in the symbol masters: run python -m tools.fyers masters"
        )
    if listed:
        backfill.run_topup(listed, masters, span)
        backfill.say(done_line(backfill))
    if commodity:
        walk = CommodityWalk(
            backfill.client,
            backfill.raw,
            out,
            masters,
            backfill.say,
            workers=backfill.workers,
        )
        walk.run_commodities(commodity, span)
        walk.say(done_line(walk))
    return 0
