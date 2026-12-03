from collections import Counter
from datetime import date, datetime
from pathlib import Path

from tools.fyers.credentials import CredentialError, load_token
from tools.fyers.gaps import GapLog
from tools.fyers.ist import IST
from tools.fyers.limiter import PER_MINUTE, STOP_AT_BREACHES, Breaches
from tools.fyers.planner import Underlying, estimate, minutes_at, vix_windows
from tools.fyers.store import Checkpoints, ErrorLog


def plural(count: int, word: str) -> str:
    return f"{count} {word}" if count == 1 else f"{count} {word}s"


def dry_run(spans: list[tuple[Underlying, date, date]], width: int) -> str:
    lines = [
        f"Plan: 1-minute candles, 100-day windows, ATM ±{width} strikes, calls and puts"
    ]
    total = 0
    for underlying, start, end in spans:
        plan = estimate(underlying, start, end, width)
        total += plan.total
        lines.append(
            f"{underlying.name} {start} to {end}: {plural(plan.total, 'request')} "
            f"(spot {plan.spot}, expiry lists {plan.expiry_lists}, "
            f"about {plan.expiries} expiries at one a week, contract lists {plan.contract_lists}, "
            f"options {plan.options}, near-month futures {plan.futures})"
        )
    first = min(start for _, start, _ in spans)
    last = max(end for _, _, end in spans)
    vix = len(vix_windows(first, last))
    total += vix
    lines.append(
        f"India VIX {first} to {last}: {plural(vix, 'request')} (if FYERS serves it)"
    )
    lines.append(
        f"Total: {plural(total, 'request')}, {minutes_at(total):.1f} minutes at {PER_MINUTE} a minute"
    )
    lines.append("Nothing was called.")
    return "\n".join(lines)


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


def download_lines(out: Path, now: datetime) -> list[str]:
    kept = Checkpoints(out).entries()
    states = Counter(entry.get("s") for entry in kept)
    kinds = Counter(entry["key"].split("/")[0] for entry in kept)
    candles = sum(entry.get("candles", 0) for entry in kept)
    done = {entry["key"] for entry in kept}
    failing = [
        key
        for key in latest(ErrorLog(out / "errors.jsonl").entries())
        if key not in done
    ]
    gap_entries = GapLog(out / "gaps.jsonl").entries()
    windows = [e for e in latest(gap_entries).values() if e.get("missing_minutes")]
    empty_days = {
        d
        for e in latest(gap_entries).values()
        for d in e.get("days_without_candles", [])
    }
    unplanned = {
        (e.get("underlying"), e.get("expiry")) for e in gap_entries if "unplanned" in e
    }
    breaches = Breaches(out / "limits.json").today(now.astimezone(IST).date())
    missing = sum(e["missing_minutes"] for e in windows)
    return [
        f"Answers kept: {len(kept)} ({states['ok']} ok, {states['no_data']} no data), {candles} candles",
        "By kind: " + ", ".join(f"{kind} {n}" for kind, n in sorted(kinds.items())),
        f"Failing: {plural(len(failing), 'request')}, asked again on the next download",
        f"Gaps: {missing} minutes missing in {plural(len(windows), 'window')} (gaps.jsonl)",
        f"Weekdays without any spot candle: {len(empty_days)}, a holiday or missing (unknown)",
        f"Expiries not planned for want of a spot close: {len(unplanned)}",
        f"Rate-limit answers today: {breaches} (a run stops at {STOP_AT_BREACHES})",
    ]


def status(
    token: Path | None, out: Path | None, now: datetime, repository: Path
) -> str:
    lines = [token_line(token, now, repository)]
    if out is None:
        lines.append("Downloads: set FYERS_OUT or pass --out")
    elif not out.is_dir():
        lines.append(f"Downloads: nothing at {out} yet")
    else:
        lines.extend(download_lines(out, now))
    return "\n".join(lines)
