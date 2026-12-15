from dataclasses import replace
from pathlib import Path

from ssp_worker.inputs import InputRefused, View, parse_json, read_hashed

SESSION_DTE_FILE = "view/session_dte.json"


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
