from dataclasses import replace
from pathlib import Path

from ssp_worker.inputs import InputRefused, View, parse_json, read_hashed

SESSION_DTE_FILE = "view/session_dte.json"
FILL_TICKS_FILE = "view/fill_ticks.json"


def read_session_dte(folder: Path, view: View) -> View:
    path = folder / SESSION_DTE_FILE
    if not path.is_file():
        return view
    hashes = dict(view.hashes)
    found = parse_json(path, read_hashed(path, hashes, SESSION_DTE_FILE))
    if not (
        isinstance(found.get("days"), dict) and isinstance(found.get("trades"), dict)
    ):
        raise InputRefused(f"{path} names no days and trades")
    return replace(view, hashes=hashes, session_dte=found)


def whole_ticks(ticks) -> dict | None:
    if not isinstance(ticks, dict):
        return None
    found = {}
    for fill_id, tick in ticks.items():
        whole = type(tick) is int and tick >= 1
        if not (isinstance(fill_id, str) and fill_id.isdigit() and whole):
            return None
        found[int(fill_id)] = tick
    return found


def read_fill_ticks(folder: Path, view: View) -> View:
    path = folder / FILL_TICKS_FILE
    if not path.is_file():
        return view
    hashes = dict(view.hashes)
    found = parse_json(path, read_hashed(path, hashes, FILL_TICKS_FILE))
    ticks = whole_ticks(found.get("ticks"))
    if ticks is None:
        raise InputRefused(f"{path} names no tick by fill")
    return replace(view, hashes=hashes, fill_ticks=ticks)
