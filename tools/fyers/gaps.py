from collections.abc import Iterable, Iterator
from dataclasses import dataclass
from datetime import date
from pathlib import Path

from tools.fyers.files import append_line, lines_of
from tools.fyers.ist import MINUTE, clock_text, days, session_minutes

SATURDAY = 5


def runs(minutes: list[int]) -> list[str]:
    groups: list[list[int]] = []
    for minute in sorted(minutes):
        if groups and minute - groups[-1][-1] == MINUTE:
            groups[-1].append(minute)
        else:
            groups.append([minute])
    return [
        clock_text(group[0])
        if len(group) == 1
        else f"{clock_text(group[0])}-{clock_text(group[-1])}"
        for group in groups
    ]


def missing_by_day(
    times: Iterable[int], trading_days: Iterable[date]
) -> dict[str, list[int]]:
    have = set(times)
    found = {
        day.isoformat(): [m for m in session_minutes(day) if m not in have]
        for day in sorted(set(trading_days))
    }
    return {day: minutes for day, minutes in found.items() if minutes}


def missing_minutes(
    times: Iterable[int], trading_days: Iterable[date]
) -> dict[str, list[str]]:
    return {
        day: runs(found) for day, found in missing_by_day(times, trading_days).items()
    }


def weekdays_without(days_with: Iterable[date], first: date, last: date) -> list[date]:
    present = set(days_with)
    return [d for d in days(first, last) if d.weekday() < SATURDAY and d not in present]


@dataclass(frozen=True)
class GapLog:
    path: Path

    def record(self, entry: dict) -> None:
        append_line(self.path, entry, sync=False)

    def entries(self) -> Iterator[dict]:
        return lines_of(self.path)
