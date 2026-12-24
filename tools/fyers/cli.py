import argparse
import os
import time
from collections.abc import Callable, Mapping
from datetime import date, datetime
from pathlib import Path

from tools.fyers import transport
from tools.fyers.answers import FyersError, TokenRejected
from tools.fyers.archive import ArchiveError
from tools.fyers.candles import CandleError, ZstdChecked
from tools.fyers.commands import (
    FINEST_STAGES,
    STAGES,
    WORKERS,
    Usage,
    World,
    do_check,
    do_daily,
    do_days,
    do_download,
    do_frames,
    do_greeks_again,
    do_login,
    do_masters,
    do_plan,
    do_status,
)
from tools.fyers.credentials import REPOSITORY, CredentialError, LoginNeeded
from tools.fyers.dailyfetch import SPOT_STAGES
from tools.fyers.expiries_command import add_expiries, do_expiries
from tools.fyers.ist import IST
from tools.fyers.ladder import STEPS
from tools.fyers.limiter import PER_MINUTE, DayBlocked
from tools.fyers.login import LoginError
from tools.fyers.rawstore import Codec, RawError, Zstd
from tools.fyers.sources import MasterError, RunDateError
from tools.fyers.topup_command import TOPUP_STAGES, do_topup
from tools.fyers.transport import NetworkError

FAILED = 1
LOG_IN = 3
BLOCKED = 4
OFFLINE = 5
COMMANDS = {
    "login": do_login,
    "masters": do_masters,
    "plan": do_plan,
    "download": do_download,
    "status": do_status,
    "frames": do_frames,
    "expiries": do_expiries,
    "days": do_days,
    "daily": do_daily,
    "topup": do_topup,
    "greeks-again": do_greeks_again,
    "check": do_check,
}
ARCHIVE = "/srv/data/DATA_DOWNLOADER/ARCHIVE"


def paced(command: argparse.ArgumentParser) -> None:
    command.add_argument("--token")
    command.add_argument(
        "--workers",
        type=int,
        default=WORKERS,
        help="requests in flight at once, all under the one per-minute limiter",
    )
    command.add_argument(
        "--per-minute",
        type=int,
        default=PER_MINUTE,
        help=f"the most requests started in a minute, at most {PER_MINUTE}",
    )


def parser() -> argparse.ArgumentParser:
    top = argparse.ArgumentParser(
        prog="python -m tools.fyers",
        description="FYERS history for every instrument, down the timeframe ladder (SRC-11). "
        "Paths come from FYERS_CREDENTIALS, FYERS_TOKEN and FYERS_OUT or the options.",
    )
    commands = top.add_subparsers(dest="command", required=True)
    login = commands.add_parser(
        "login", help="log in on FYERS' page and save the day's token"
    )
    login.add_argument(
        "--credentials", help="JSON file with app_id, app_secret, redirect_uri"
    )
    login.add_argument("--token", help="where the day's token is kept, outside git")
    login.add_argument(
        "--listen", type=int, metavar="PORT", help="take the redirect on 127.0.0.1:PORT"
    )
    masters = commands.add_parser(
        "masters", help="fetch FYERS' public symbol masters into _raw"
    )
    plan = commands.add_parser(
        "plan", help="count the requests per stage and step, calling nothing"
    )
    plan.add_argument("--dry-run", action="store_true", required=True)
    download = commands.add_parser(
        "download", help="fetch the stages in order, resuming"
    )
    paced(download)
    download.add_argument("--stage", type=int, choices=STAGES, action="append")
    download.add_argument(
        "--parsers",
        type=int,
        default=1,
        help="processes that read kept answers again when a walk is redone",
    )
    daily = commands.add_parser(
        "daily",
        help="fetch the daily candles of the indices and stocks, keeping what is kept",
    )
    paced(daily)
    daily.add_argument("--stage", type=int, choices=SPOT_STAGES, action="append")
    topup = commands.add_parser(
        "topup",
        help="fetch the 1MIN days since the download's run date, each instrument "
        "from where its kept answers end",
    )
    paced(topup)
    topup.add_argument(
        "--stage",
        type=int,
        choices=TOPUP_STAGES,
        action="append",
        help="1 to 4 as in download, 6 the MCX futures, 7 the MCX options and "
        "8 the F&O of the NSE stocks that have none today, each since October 2018",
    )
    topup.add_argument(
        "--to",
        type=date.fromisoformat,
        help="the last day asked, when it is before the last finished one",
    )
    topup.add_argument(
        "--dry-run", action="store_true", help="count the requests, calling nothing"
    )
    again = commands.add_parser(
        "greeks-again",
        help="ask FYERS again for the Greeks of options kept without them (SRC-16)",
    )
    paced(again)
    again.add_argument("--stage", type=int, choices=FINEST_STAGES, action="append")
    again.add_argument("--underlying", help="one chain: NIFTY, SENSEX, RELIANCE, ...")
    again.add_argument("--from", dest="start", type=date.fromisoformat)
    again.add_argument("--to", dest="end", type=date.fromisoformat)
    again.add_argument(
        "--dry-run", action="store_true", help="count the requests, calling nothing"
    )
    again.add_argument(
        "--list",
        help="with --dry-run, save the requests in this file; without, ask the "
        "requests a dry run saved there, walking nothing again",
    )
    state = commands.add_parser("status", help="the token and what the downloads hold")
    state.add_argument("--token")
    frames = commands.add_parser(
        "frames", help="write the BAR-5 and BAR-6 day files from the kept answers"
    )
    frames.add_argument("--stage", type=int, choices=(1, 2, 3, 4), action="append")
    frames.add_argument("--step", choices=[s.name for s in STEPS[:9]], default="1MIN")
    frames.add_argument("--from", dest="start", type=date.fromisoformat, required=True)
    frames.add_argument("--to", dest="end", type=date.fromisoformat, required=True)
    frames.add_argument(
        "--futures-only",
        action="store_true",
        help="rewrite only the FUTURES day files, reading only the futures answers",
    )
    days = commands.add_parser(
        "days",
        help="write the 1DAY year files of the indices and stocks from their 1MIN days",
    )
    days.add_argument(
        "--only", help="one folder under 1MIN: INDEX, INDEX/NSE/NIFTY, EQUITY/NSE, ..."
    )
    days.add_argument("--year", type=int, action="append")
    days.add_argument(
        "--again",
        action="store_true",
        help="build a year again even when its file holds every day of its minutes",
    )
    check = commands.add_parser(
        "check", help="compare a FYERS day with the per-second archive"
    )
    check.add_argument("--day", type=date.fromisoformat, required=True)
    check.add_argument(
        "--underlying", required=True, help="the archive's folder: NIFTY, SENSEX, ..."
    )
    check.add_argument("--archive", default=ARCHIVE)
    add_expiries(commands)
    ours = (masters, plan, download, daily, topup, again, state, frames, days, check)
    for command in ours:
        command.add_argument(
            "--out", help="FYERS_OUT: where _raw, _coverage and _state live"
        )
    return top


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
    codec: Callable[[], Codec] = Zstd,
    candles: Callable[[], Codec] = ZstdChecked,
) -> int:
    options = parser().parse_args(argv)
    world = World(environ, now, send, read, write, sleep, repository, codec, candles)
    try:
        return COMMANDS[options.command](options, world)
    except (LoginNeeded, TokenRejected) as error:
        write(str(error))
        return LOG_IN
    except DayBlocked as error:
        write(str(error))
        return BLOCKED
    except NetworkError as error:
        write(f"{error}; run the command again, a download resumes")
        return OFFLINE
    except (
        Usage,
        CredentialError,
        LoginError,
        FyersError,
        RawError,
        MasterError,
        RunDateError,
        ArchiveError,
        CandleError,
    ) as error:
        write(str(error))
        return FAILED
