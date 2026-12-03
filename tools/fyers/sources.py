from collections.abc import Callable
from datetime import date
from pathlib import Path

from tools.fyers.masters import NAMES, Master, latest_folder, parse, url_of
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


def load_masters(raw: Raw) -> tuple[date | None, dict[str, Master]]:
    folder = latest_folder(raw.root)
    if folder is None:
        return None, {}
    found = {}
    for name in NAMES:
        path = Path(folder) / f"{name}.csv{raw.codec.suffix}"
        if path.is_file():
            found[name] = parse(raw.read_file(path).decode("utf-8"))
    return date.fromisoformat(Path(folder).name), found
