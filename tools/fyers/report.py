from collections import Counter
from collections.abc import Container
from datetime import date, datetime
from functools import cache, partial
from pathlib import Path

from tools.fyers.coverage import key_asked_again, recorded_stops
from tools.fyers.credentials import CredentialError, load_token
from tools.fyers.gaps import GapLog
from tools.fyers.greeks import REFUSED, greekless_windows
from tools.fyers.ist import IST
from tools.fyers.limiter import DAILY_STOP, STOP_AT_BREACHES, Breaches, Daily
from tools.fyers.rawstore import ErrorLog, Raw
from tools.fyers.sources import begun_on

SKIPPED = "skipped"
NOT_ASKED = (
    "(before a series' first day on FYERS, or on an endpoint the download "
    "no longer asks)"
)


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


def missing_in(gaps: GapLog) -> dict[str, tuple[int, int]]:
    return {
        e["key"]: (e.get("missing_minutes", 0), len(e.get("missing_days", [])))
        for e in gaps.entries()
        if "key" in e
    }


def refused_lines(out: Path, done: Container[str], day: date) -> list[str]:
    entries = ErrorLog(out / "_state" / "errors.jsonl").entries()
    errors = dict.fromkeys(e["key"] for e in entries if "key" in e)
    refused = [k for k in errors if k not in done and k != SKIPPED]
    stops = cache(partial(recorded_stops, out / "_coverage"))
    failing = [k for k in refused if key_asked_again(k, day, stops)]
    settled = len(refused) - len(failing)
    return [
        f"Failing: {plural(len(failing), 'request')}, asked again on the next download",
        f"Not asked again: {plural(settled, 'refused request')} {NOT_ASKED}",
    ]


def download_lines(
    out: Path, raw: Raw, now: datetime, masters_day: object, run_day: date | None
) -> list[str]:
    steps, states, candles = Counter(), Counter(), 0
    for entry in raw.entries():
        steps[entry["key"].split("/")[0]] += 1
        states[entry.get("s")] += 1
        candles += entry.get("candles", 0)
    waiting = greekless_windows(raw)
    state = out / "_state"
    today = now.astimezone(IST).date()
    day = run_day or begun_on(raw) or today
    gaps = missing_in(GapLog(state / "gaps.jsonl"))
    minutes = sum(missing for missing, _ in gaps.values())
    whole = sum(days for _, days in gaps.values())
    root = out / "_coverage"
    covered = Counter(p.relative_to(root).parts[0] for p in root.rglob("*.json"))
    breaches = Breaches(state / "limits.json").today(today)
    spent = Daily(state / "requests.json").today(today)
    skipped = sum(
        1 for e in ErrorLog(state / "errors.jsonl").entries() if e.get("key") == SKIPPED
    )
    return [
        f"Masters: {masters_day or 'none yet; run masters'}",
        (
            f"Answers kept: {steps.total()} ({states['ok']} ok, {states['no_data']} no data, "
            f"{states[REFUSED]} Greeks refused), "
            f"{candles} candles"
        ),
        "By step: " + ", ".join(f"{name} {n}" for name, n in sorted(steps.items())),
        "Instruments covered: "
        + ", ".join(f"{k} {n}" for k, n in sorted(covered.items())),
        *refused_lines(out, raw.done, day),
        (
            f"Gaps: {minutes} minutes and {plural(whole, 'whole day')} missing "
            f"in {len(gaps)} series (_state/gaps.jsonl)"
        ),
        f"Skipped: {plural(skipped, 'unreadable symbol')}, never asked",
        (
            f"Greeks: {len(waiting)} option series kept without Greeks, "
            f"{sum(waiting.values())} windows asked again with them"
        ),
        f"Requests today: {spent} (a run stops at {DAILY_STOP}; FYERS allows 500000)",
        f"Rate-limit breaches today: {breaches} (a run stops at {STOP_AT_BREACHES})",
    ]


def status(
    token: Path | None,
    out: Path | None,
    raw: Raw | None,
    now: datetime,
    repository: Path,
    masters_day: object = None,
    run_day: date | None = None,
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
        lines.extend(download_lines(out, raw, now, masters_day, run_day))
    return "\n".join(lines)
