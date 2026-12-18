from datetime import date

from tools.fyers.client import FyersClient
from tools.fyers.commands import Usage, World, run_log
from tools.fyers.credentials import load_token
from tools.fyers.files import read_lines
from tools.fyers.limiter import PER_MINUTE, Breaches, Daily, Limiter
from tools.fyers.masters import Master
from tools.fyers.rawstore import Raw
from tools.fyers.seconds import Seconds
from tools.fyers.seconds_dry import dry_run_lines
from tools.fyers.seconds_plan import SECONDS
from tools.fyers.sources import fetch_masters, load_masters
from tools.fyers.universe import FIRST_UNDERLYINGS


def todays_masters(world: World, raw: Raw, today: date) -> dict[str, Master]:
    masters = load_masters(raw, today)[1]
    if masters:
        return masters
    world.write(
        f"No symbol masters of {today} under {raw.root / 'masters'}: "
        "fetching FYERS' public files"
    )
    return fetch_masters(world.send, raw, today)


def checked(options) -> None:
    if not 1 <= options.per_minute <= PER_MINUTE:
        raise Usage(f"--per-minute must be from 1 to {PER_MINUTE}")
    if options.workers < 1:
        raise Usage("--workers must be at least 1")


def do_seconds(options, world: World) -> int:
    checked(options)
    out = world.path(options.out, "FYERS_OUT", "out")
    today = world.today()
    state = out / "_state"
    raw = Raw(out, world.codec(), state / SECONDS / "checkpoints.jsonl")
    if options.dry_run:
        masters = todays_masters(world, raw, today)
        edges = read_lines(state / SECONDS / "edges.jsonl")
        for line in dry_run_lines(raw, masters, today, edges, options.per_minute):
            world.write(line)
        return 0
    token = load_token(
        world.path(options.token, "FYERS_TOKEN", "token"), world.now(), world.repository
    )
    masters = todays_masters(world, raw, today)
    limiter = Limiter(
        Breaches(state / "limits.json"),
        world.today,
        sleep=world.sleep,
        per_minute=options.per_minute,
        daily=Daily(state / "requests.json"),
    )
    limiter.check()
    say = run_log(out, world)
    say(
        f"5-second candles of {', '.join(FIRST_UNDERLYINGS)} for the days before "
        f"{today}; FYERS_OUT {out}"
    )
    client = FyersClient(world.send, token, limiter, sleep=world.sleep)
    job = Seconds(client, raw, out, masters, say, workers=options.workers)
    job.run_seconds(today)
    done = job.summary
    say(
        f"Done: {done.fetched} fetched, {done.reused} kept from earlier runs, "
        f"{done.failed} failed."
    )
    return 0
