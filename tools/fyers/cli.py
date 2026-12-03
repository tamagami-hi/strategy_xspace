import argparse
import os
import time
from collections.abc import Callable, Mapping
from datetime import date, datetime
from pathlib import Path

from tools.fyers import transport
from tools.fyers.answers import FyersError, TokenRejected
from tools.fyers.client import FyersClient
from tools.fyers.credentials import (
    REPOSITORY,
    CredentialError,
    LoginNeeded,
    load_credentials,
    load_token,
    save_token,
)
from tools.fyers.download import Job, Span, open_download
from tools.fyers.ist import IST
from tools.fyers.limiter import Breaches, DayBlocked, Limiter
from tools.fyers.listen import listen
from tools.fyers.login import (
    LoginError,
    auth_code_from_redirect,
    authorize_url,
    exchange,
    new_state,
)
from tools.fyers.planner import FIRST_SLICE, STRIKES_EACH_SIDE, UNDERLYINGS
from tools.fyers.report import dry_run, status
from tools.fyers.transport import NetworkError

FAILED = 1
LOG_IN = 3
BLOCKED = 4
OFFLINE = 5
FIRST = "first"


class Usage(Exception):
    pass


def day_or_first(text: str) -> date | str:
    return text if text == FIRST else date.fromisoformat(text)


def parser() -> argparse.ArgumentParser:
    top = argparse.ArgumentParser(
        prog="python -m tools.fyers",
        description="FYERS 1-minute history for NIFTY and SENSEX (SRC-10). "
        "Paths come from FYERS_CREDENTIALS, FYERS_TOKEN and FYERS_OUT or the options.",
    )
    commands = top.add_subparsers(dest="command", required=True)
    login = commands.add_parser(
        "login", help="print FYERS' login address, take the redirect, save the token"
    )
    login.add_argument(
        "--credentials", help="JSON file with app_id and app_secret, outside git"
    )
    login.add_argument("--token", help="where the day's token is kept, outside git")
    login.add_argument(
        "--listen",
        type=int,
        metavar="PORT",
        help="take FYERS' redirect on 127.0.0.1:PORT (the redirect_uri's port)",
    )
    plan = commands.add_parser(
        "plan", help="count the requests a download makes, calling nothing"
    )
    plan.add_argument("--dry-run", action="store_true", required=True)
    download = commands.add_parser(
        "download", help="fetch the plan, resuming where it stopped"
    )
    download.add_argument("--token")
    download.add_argument(
        "--out", help="the folder for answers, checkpoints, gaps and errors"
    )
    for command in (plan, download):
        command.add_argument(
            "--from",
            dest="start",
            type=day_or_first,
            default=FIRST_SLICE[0],
            help="yyyy-mm-dd, or 'first' for each underlying's first date",
        )
        command.add_argument(
            "--to", dest="end", type=date.fromisoformat, default=FIRST_SLICE[1]
        )
        command.add_argument(
            "--underlying", choices=sorted(UNDERLYINGS), action="append"
        )
        command.add_argument(
            "--strikes",
            type=int,
            default=STRIKES_EACH_SIDE,
            help="strikes each side of the ATM",
        )
    state = commands.add_parser("status", help="the token and what the downloads hold")
    state.add_argument("--token")
    state.add_argument("--out")
    return top


def path_of(
    given: str | None, environ: Mapping[str, str], name: str, what: str
) -> Path:
    chosen = given or environ.get(name)
    if not chosen:
        raise Usage(f"set {name} or pass --{what}")
    return Path(chosen)


def ranges(options: argparse.Namespace) -> list[tuple]:
    names = options.underlying or sorted(UNDERLYINGS, key=["NIFTY", "SENSEX"].index)
    chosen = [UNDERLYINGS[name] for name in dict.fromkeys(names)]
    found = []
    for underlying in chosen:
        start = (
            underlying.first
            if options.start == FIRST
            else max(options.start, underlying.first)
        )
        if start > options.end:
            raise Usage(
                f"{underlying.name} has no data before {options.end}; its first date is {underlying.first}"
            )
        found.append((underlying, start, options.end))
    if options.strikes < 0:
        raise Usage("--strikes cannot be negative")
    return found


def do_login(options, environ, now, send, read, write, repository) -> int:
    credentials = load_credentials(
        path_of(options.credentials, environ, "FYERS_CREDENTIALS", "credentials"),
        repository,
    )
    token_path = path_of(options.token, environ, "FYERS_TOKEN", "token")
    if options.listen is not None:
        saved, token = listen(
            credentials,
            token_path,
            options.listen,
            now=now,
            send=send,
            write=write,
            repository=repository,
        )
        write(
            f"Token saved to {saved}; it expires at {token.expires_at:%Y-%m-%d %H:%M} IST."
        )
        return 0
    state = new_state()
    write(
        "Open this address, log in on FYERS' own page, then paste the whole address it sends you to:"
    )
    write(authorize_url(credentials, state))
    code = auth_code_from_redirect(read("Address: "), state)
    token = exchange(send, credentials, code, now())
    saved = save_token(token_path, token, repository)
    write(
        f"Token saved to {saved}; it expires at {token.expires_at:%Y-%m-%d %H:%M} IST."
    )
    return 0


def do_download(options, environ, now, send, write, sleep, repository) -> int:
    token = load_token(
        path_of(options.token, environ, "FYERS_TOKEN", "token"), now(), repository
    )
    out = path_of(options.out, environ, "FYERS_OUT", "out")
    chosen = ranges(options)
    today = now().astimezone(IST).date()
    if options.end >= today:
        raise Usage("--to must be a finished day, before today")
    limiter = Limiter(
        Breaches(out / "limits.json"), lambda: now().astimezone(IST).date(), sleep=sleep
    )
    limiter.check()
    client = FyersClient(send, token, limiter)
    spans = tuple(Span(underlying, start, end) for underlying, start, end in chosen)
    summary = open_download(out, client, write).run(Job(spans, options.strikes, today))
    write(
        f"Done: {summary.fetched} fetched, {summary.reused} kept from earlier runs, {summary.failed} failed."
    )
    return 0


def main(
    argv: list[str] | None = None,
    *,
    environ: Mapping[str, str] = os.environ,
    now: Callable[[], datetime] = lambda: datetime.now(IST),
    send: Callable = transport.send,
    read: Callable[[str], str] = input,
    write: Callable[[str], None] = print,
    sleep: Callable[[float], None] = time.sleep,
    repository: Path = REPOSITORY,
) -> int:
    options = parser().parse_args(argv)
    try:
        if options.command == "login":
            return do_login(options, environ, now, send, read, write, repository)
        if options.command == "plan":
            write(dry_run(ranges(options), options.strikes))
            return 0
        if options.command == "download":
            return do_download(options, environ, now, send, write, sleep, repository)
        token = options.token or environ.get("FYERS_TOKEN")
        out = options.out or environ.get("FYERS_OUT")
        write(
            status(
                Path(token) if token else None,
                Path(out) if out else None,
                now(),
                repository,
            )
        )
        return 0
    except (LoginNeeded, TokenRejected) as error:
        write(str(error))
        return LOG_IN
    except DayBlocked as error:
        write(str(error))
        return BLOCKED
    except NetworkError as error:
        write(f"{error}; run the command again, a download resumes")
        return OFFLINE
    except (Usage, CredentialError, LoginError, FyersError) as error:
        write(str(error))
        return FAILED
