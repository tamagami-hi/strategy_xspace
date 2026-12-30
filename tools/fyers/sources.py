import json
from collections.abc import Callable, Iterator
from datetime import date, timedelta
from pathlib import Path

from tools.fyers.files import write_json
from tools.fyers.ist import ist_day
from tools.fyers.masters import (
    NAMES,
    Master,
    dated_folders,
    latest_folder,
    parse,
    url_of,
)
from tools.fyers.rawstore import Raw
from tools.fyers.transport import Reply

OK = 200


class MasterError(Exception):
    pass


def fetch_masters(
    send: Callable[[str, str, dict, bytes | None], Reply], raw: Raw, today: date
) -> dict[str, Master]:
    found = {}
    for name in NAMES:
        reply = send("GET", url_of(name), {}, None)
        if reply.status != OK:
            raise MasterError(f"{url_of(name)} answered {reply.status}")
        raw.keep_file(f"masters/{today}/{name}", ".csv", reply.text.encode("utf-8"))
        found[name] = parse(reply.text)
    return found


class RunDateError(Exception):
    pass


def begun_on(raw: Raw) -> date | None:
    ends = (
        int(entry["key"].rsplit("/", 1)[1].split("-")[1])
        for entry in raw.entries()
        if entry["key"].startswith(("1MIN/history/", "1MIN/history-oi/"))
    )
    newest = max(ends, default=None)
    return None if newest is None else ist_day(newest) + timedelta(days=1)


def run_date(path: Path, today: date, begun: date | None = None) -> date:
    if not path.is_file():
        chosen = begun or today
        write_json(path, {"date": chosen.isoformat()})
        return chosen
    try:
        return date.fromisoformat(json.loads(path.read_text())["date"])
    except (json.JSONDecodeError, KeyError, TypeError, ValueError):
        raise RunDateError(f"the run date in {path} is unreadable") from None


def pinned(path: Path) -> date | None:
    try:
        return date.fromisoformat(json.loads(path.read_text())["date"])
    except (FileNotFoundError, json.JSONDecodeError, KeyError, TypeError, ValueError):
        return None


def master_in(raw: Raw, folder: Path, name: str) -> Master | None:
    path = folder / f"{name}.csv{raw.codec.suffix}"
    return parse(raw.read_file(path).decode("utf-8")) if path.is_file() else None


def masters_kept(raw: Raw, names: tuple[str, ...]) -> Iterator[Master]:
    for folder in dated_folders(raw.root):
        for name in names:
            master = master_in(raw, folder, name)
            if master is not None:
                yield master


def load_masters(
    raw: Raw, day: date | None = None
) -> tuple[date | None, dict[str, Master]]:
    folder = (
        latest_folder(raw.root)
        if day is None
        else raw.root / "masters" / day.isoformat()
    )
    if folder is None or not folder.is_dir():
        return None, {}
    held = {name: master_in(raw, folder, name) for name in NAMES}
    found = {name: master for name, master in held.items() if master is not None}
    return date.fromisoformat(folder.name), found
