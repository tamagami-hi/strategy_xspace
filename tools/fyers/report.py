from collections import Counter
from datetime import datetime
from pathlib import Path

from tools.fyers.credentials import CredentialError, load_token
from tools.fyers.gaps import GapLog
from tools.fyers.greeks import REFUSED, greekless, re_ask_windows
from tools.fyers.ist import IST
from tools.fyers.limiter import DAILY_STOP, STOP_AT_BREACHES, Breaches, Daily
from tools.fyers.rawstore import ErrorLog, Raw


def plural(count: int, word: str) -> str:
    return f"{count} {word}" if count == 1 else f"{count} {word}s"


def token_line(path: Path | None, now: datetime, repository: Path) -> str:
    if path is None:
        return "Token: set FYERS_TOKEN or pass --token"
    try:
        token = load_token(path, now, repository)
    except CredentialError as error:
        return f"Token: {error}"
    return f"Token: valid until {token.expires_at:%Y-%m-%d %H:%M} IST"


def latest(entries: list[dict]) -> dict[str, dict]:
    return {entry["key"]: entry for entry in entries if "key" in entry}


def download_lines(
    out: Path, raw: Raw, now: datetime, masters_day: object
) -> list[str]:
    kept = raw.entries()
    steps = Counter(entry["key"].split("/")[0] for entry in kept)
    states = Counter(entry.get("s") for entry in kept)
    candles = sum(entry.get("candles", 0) for entry in kept)
    done = {entry["key"] for entry in kept}
    state = out / "_state"
    errors = latest(ErrorLog(state / "errors.jsonl").entries())
    failing = [k for k in errors if k not in done and k != "skipped"]
    gaps = [e for e in latest(GapLog(state / "gaps.jsonl").entries()).values()]
    minutes = sum(e.get("missing_minutes", 0) for e in gaps)
    whole = sum(len(e.get("missing_days", [])) for e in gaps)
    root = out / "_coverage"
    covered = Counter(p.relative_to(root).parts[0] for p in root.rglob("*.json"))
    today = now.astimezone(IST).date()
    breaches = Breaches(state / "limits.json").today(today)
    spent = Daily(state / "requests.json").today(today)
    skipped = sum(
        1
        for e in ErrorLog(state / "errors.jsonl").entries()
        if e.get("key") == "skipped"
    )
    return [
        f"Masters: {masters_day or 'none yet; run masters'}",
        (
            f"Answers kept: {len(kept)} ({states['ok']} ok, {states['no_data']} no data, "
            f"{states[REFUSED]} Greeks refused), "
            f"{candles} candles"
        ),
        "By step: " + ", ".join(f"{name} {n}" for name, n in sorted(steps.items())),
        "Instruments covered: "
        + ", ".join(f"{k} {n}" for k, n in sorted(covered.items())),
        f"Failing: {plural(len(failing), 'request')}, asked again on the next download",
        (
            f"Gaps: {minutes} minutes and {plural(whole, 'whole day')} missing "
            f"in {len(gaps)} series (_state/gaps.jsonl)"
        ),
        f"Skipped: {plural(skipped, 'unreadable symbol')}, never asked",
        (
            f"Greeks: {len(greekless(raw))} option series kept without Greeks, "
            f"{re_ask_windows(raw)} windows asked again with them"
        ),
        f"Requests today: {spent} (a run stops at {DAILY_STOP}; FYERS allows 500000)",
        f"Rate-limit answers today: {breaches} (a run stops at {STOP_AT_BREACHES})",
    ]


def status(
    token: Path | None,
    out: Path | None,
    raw: Raw | None,
    now: datetime,
    repository: Path,
    masters_day: object = None,
    run_day: object = None,
) -> str:
    lines = [token_line(token, now, repository)]
    if out is None or raw is None:
        lines.append("Downloads: set FYERS_OUT or pass --out")
    elif not out.is_dir():
        lines.append(f"Downloads: nothing at {out} yet")
    else:
        lines.append(
            f"Run date: {run_day or 'not pinned yet; the first download pins today'}"
        )
        lines.extend(download_lines(out, raw, now, masters_day))
    return "\n".join(lines)
