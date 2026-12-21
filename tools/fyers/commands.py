from collections.abc import Callable, Mapping
from dataclasses import dataclass
from datetime import UTC, date, datetime
from pathlib import Path

from tools.fyers.again import (
    GreeksAgain,
    NoSuchChain,
    NotAList,
    asked_line,
    asks_of,
    chains_of,
    read_list,
    save_list,
)
from tools.fyers.backfill import Backfill
from tools.fyers.check import check_day, summary
from tools.fyers.client import FyersClient
from tools.fyers.credentials import load_credentials, load_token, save_token
from tools.fyers.dailyfetch import SPOT_STAGES, DailyBackfill
from tools.fyers.daybars import DAYS, OnlyRefused, write_days
from tools.fyers.estimate import dry_run
from tools.fyers.files import append_line, write_json
from tools.fyers.frames import write_frames
from tools.fyers.ist import IST
from tools.fyers.ladder import STEPS
from tools.fyers.limiter import PER_MINUTE, Breaches, Daily, Limiter
from tools.fyers.listen import listen
from tools.fyers.login import (
    auth_code_from_redirect,
    authorize_url,
    exchange,
    new_state,
)
from tools.fyers.rawstore import Codec, Raw, prepare
from tools.fyers.report import status
from tools.fyers.sources import begun_on, fetch_masters, load_masters, pinned, run_date
from tools.fyers.topup import Span, TopUp, expected_text, last_day

STAGES = (1, 2, 3, 4, 5)
FINEST_STAGES = (1, 2, 3, 4)
RUN_DATE = "run.json"
CHANGED = "candles.changed.json"
TIMEFRAMES = tuple(step.name for step in STEPS)
COARSER = 5


WORKERS = 6


class Usage(Exception):
    pass


@dataclass(frozen=True)
class World:
    environ: Mapping[str, str]
    now: Callable[[], datetime]
    send: Callable
    read: Callable[[str], str]
    write: Callable[[str], None]
    sleep: Callable[[float], None]
    repository: Path
    codec: Callable[[], Codec]
    candles: Callable[[], Codec]

    def path(self, given: str | None, name: str, option: str) -> Path:
        chosen = given or self.environ.get(name)
        if not chosen:
            raise Usage(f"set {name} or pass --{option}")
        return Path(chosen)

    def optional(self, given: str | None, name: str) -> Path | None:
        chosen = given or self.environ.get(name)
        return Path(chosen) if chosen else None

    def today(self):
        return self.now().astimezone(IST).date()


def saved_line(saved: Path, token) -> str:
    return (
        f"Token saved to {saved}; it expires at {token.expires_at:%Y-%m-%d %H:%M} IST."
    )


def do_login(options, world: World) -> int:
    credentials_path = world.path(
        options.credentials, "FYERS_CREDENTIALS", "credentials"
    )
    credentials = load_credentials(credentials_path, world.repository)
    token_path = world.path(options.token, "FYERS_TOKEN", "token")
    if options.listen is not None:
        saved, token = listen(
            credentials,
            token_path,
            options.listen,
            now=world.now,
            send=world.send,
            write=world.write,
            repository=world.repository,
        )
        world.write(saved_line(saved, token))
        return 0
    state = new_state()
    world.write(
        "Open this address, log in on FYERS' own page, then paste the whole address:"
    )
    world.write(authorize_url(credentials, state))
    code = auth_code_from_redirect(world.read("Address: "), state)
    token = exchange(world.send, credentials, code, world.now())
    world.write(saved_line(save_token(token_path, token, world.repository), token))
    return 0


def do_masters(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    prepare(out, TIMEFRAMES)
    found = fetch_masters(world.send, Raw(out, world.codec()), world.today())
    for name, master in found.items():
        world.write(
            f"{name}: {len(master.listings)} listings, {master.skipped} rows unread"
        )
    return 0


def do_plan(options, world: World) -> int:
    out = world.optional(options.out, "FYERS_OUT")
    raw = Raw(out, world.codec()) if out is not None and out.is_dir() else None
    day = (
        pinned(out / "_state" / RUN_DATE) if raw is not None else None
    ) or world.today()
    masters = (
        (load_masters(raw, day)[1] or load_masters(raw)[1]) if raw is not None else {}
    )
    world.write(dry_run(masters, raw, day))
    return 0


def run_log(out: Path, world: World) -> Callable[[str], None]:
    path = out / "_state" / "runs" / f"{world.now():%Y%m%dT%H%M%S}.jsonl"

    def say(line: str) -> None:
        world.write(line)
        append_line(path, {"at": world.now().isoformat(), "line": line})

    return say


def started(options, world: World, kind: type[Backfill]) -> tuple[Backfill, date]:
    token = load_token(
        world.path(options.token, "FYERS_TOKEN", "token"), world.now(), world.repository
    )
    out = world.path(options.out, "FYERS_OUT", "out")
    prepare(out, TIMEFRAMES)
    raw = Raw(out, world.codec())
    if not load_masters(raw)[1]:
        raise Usage(
            f"no symbol masters under {out}/_raw/masters: run python -m tools.fyers masters"
        )
    state = out / "_state"
    day = run_date(state / RUN_DATE, world.today(), begun_on(raw))
    masters = load_masters(raw, day)[1]
    if not masters:
        raise Usage(
            f"the masters of the run date {day} are not under {out}/_raw/masters"
        )
    if not 1 <= options.per_minute <= PER_MINUTE:
        raise Usage(f"--per-minute must be from 1 to {PER_MINUTE}")
    daily = Daily(state / "requests.json")
    limiter = Limiter(
        Breaches(state / "limits.json"),
        world.today,
        sleep=world.sleep,
        per_minute=options.per_minute,
        daily=daily,
    )
    limiter.check()
    say = run_log(out, world)
    say(f"Run date {day} (pinned in _state/{RUN_DATE}); FYERS_OUT {out}")
    if options.workers < 1:
        raise Usage("--workers must be at least 1")
    parsers = getattr(options, "parsers", 1)
    if parsers < 1:
        raise Usage("--parsers must be at least 1")
    client = FyersClient(world.send, token, limiter, sleep=world.sleep)
    backfill = kind(
        client, raw, out, masters, say, workers=options.workers, parsers=parsers
    )
    return backfill, day


def done_line(backfill: Backfill) -> str:
    done = backfill.summary
    return (
        f"Done: {done.fetched} fetched, {done.reused} kept from earlier runs, "
        f"{done.covered} instruments covered before and not read, {done.failed} failed."
    )


def do_download(options, world: World) -> int:
    backfill, day = started(options, world, Backfill)
    chosen = sorted(set(options.stage or STAGES))
    finest = tuple(n for n in chosen if n != COARSER)
    if finest:
        backfill.run(finest, STEPS[:1], day)
    if COARSER in chosen:
        backfill.run(tuple(n for n in STAGES if n != COARSER), STEPS, day)
    backfill.say(done_line(backfill))
    return 0


def do_daily(options, world: World) -> int:
    backfill, day = started(options, world, DailyBackfill)
    backfill.run_days(tuple(sorted(set(options.stage or SPOT_STAGES))), day)
    backfill.say(done_line(backfill))
    return 0


def topup_span(out: Path, raw: Raw, world: World) -> tuple[Span, dict]:
    first = pinned(out / "_state" / RUN_DATE)
    if first is None:
        raise Usage("nothing to top up: run python -m tools.fyers download first")
    last = last_day(world.now())
    listed, masters = load_masters(raw)
    if listed is None or listed < last:
        raise Usage(
            f"the newest symbol masters are of {listed}, before {last}: "
            "run python -m tools.fyers masters"
        )
    return Span(first, last, world.today()), masters


def do_topup(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    numbers = tuple(sorted(set(options.stage or FINEST_STAGES)))
    if options.dry_run:
        raw = Raw(out, world.codec())
        span, masters = topup_span(out, raw, world)
        world.write(expected_text(masters, raw, numbers, span))
        return 0
    backfill, _ = started(options, world, TopUp)
    span, masters = topup_span(out, backfill.raw, world)
    backfill.run_topup(numbers, masters, span)
    backfill.say(done_line(backfill))
    return 0


def again_asks(options, world: World, raw: Raw, masters: dict) -> list:
    if (options.start is None) != (options.end is None):
        raise Usage("--from and --to go together")
    span = None if options.start is None else (options.start, options.end)
    if span and span[0] > span[1]:
        raise Usage("--from must not be after --to")
    numbers = tuple(sorted(set(options.stage or FINEST_STAGES)))
    try:
        chains = chains_of(masters, numbers, options.underlying or "")
    except NoSuchChain as error:
        raise Usage(str(error)) from None
    return asks_of(raw, chains, span, world.today(), world.write)


def again_dry_run(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    raw = Raw(out, world.codec())
    asks = again_asks(options, world, raw, masters_for(raw, out))
    if options.list is None:
        world.write(f"{asked_line(asks)} Nothing was called.")
        return 0
    save_list(Path(options.list), asks, world.now())
    world.write(
        f"{asked_line(asks)} Nothing was called. The list is saved in {options.list}."
    )
    return 0


def saved_asks(options) -> tuple[str, list]:
    narrowed = (options.stage, options.underlying, options.start, options.end)
    if any(given is not None for given in narrowed):
        raise Usage(
            "--list asks the requests a dry run saved: "
            "give --stage, --underlying, --from and --to to the dry run"
        )
    try:
        return read_list(Path(options.list))
    except NotAList as error:
        raise Usage(str(error)) from None


def do_greeks_again(options, world: World) -> int:
    if options.dry_run:
        return again_dry_run(options, world)
    saved = None if options.list is None else saved_asks(options)
    backfill, _ = started(options, world, GreeksAgain)
    if saved is None:
        asks = again_asks(options, world, backfill.raw, backfill.masters)
        backfill.say(asked_line(asks))
    else:
        saved_at, asks = saved
        backfill.say(f"{asked_line(asks)} From the list saved at {saved_at}.")
    backfill.run_again(asks)
    backfill.say(done_line(backfill))
    return 0


def do_status(options, world: World) -> int:
    out = world.optional(options.out, "FYERS_OUT")
    raw = Raw(out, world.codec()) if out is not None and out.is_dir() else None
    day = load_masters(raw)[0] if raw is not None else None
    run = pinned(out / "_state" / RUN_DATE) if raw is not None else None
    token = world.optional(options.token, "FYERS_TOKEN")
    world.write(status(token, out, raw, world.now(), world.repository, day, run))
    return 0


def masters_for(raw: Raw, out: Path) -> dict:
    day = pinned(out / "_state" / RUN_DATE)
    masters = (load_masters(raw, day)[1] if day else {}) or load_masters(raw)[1]
    if not masters:
        raise Usage(
            f"no symbol masters under {out}/_raw/masters: run python -m tools.fyers masters"
        )
    return masters


def do_frames(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    if options.start > options.end:
        raise Usage("--from must not be after --to")
    raw = Raw(out, world.codec())
    step = next(s for s in STEPS if s.name == options.step)
    chosen = tuple(sorted(set(options.stage or FINEST_STAGES)))
    written = write_frames(
        raw,
        out,
        masters_for(raw, out),
        chosen,
        step,
        options.start,
        options.end,
        world.candles(),
        world.write,
        options.futures_only,
    )
    world.write(f"{written} day files written under {out / step.name}")
    if written:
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
    return 0


def do_days(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    try:
        raw = Raw(out, world.codec())
        outcome = write_days(
            out,
            raw,
            masters_for(raw, out),
            world.candles(),
            world.write,
            options.only or "",
            tuple(options.year or ()),
            options.again,
        )
    except OnlyRefused as error:
        raise Usage(str(error)) from None
    world.write(
        f"{outcome.written} year files written under {out / DAYS};"
        f" {outcome.kept} already held every day of their minutes"
    )
    return 0


def do_check(options, world: World) -> int:
    out = world.path(options.out, "FYERS_OUT", "out")
    report = check_day(
        out,
        Path(options.archive),
        options.underlying,
        options.day,
        world.codec(),
        world.candles(),
    )
    path = out / "_state" / "checks" / f"{options.day}-{options.underlying}.json"
    write_json(path, report)
    world.write(summary(report))
    world.write(f"Report: {path}")
    return 0
