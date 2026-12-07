import json
from datetime import date, datetime
from pathlib import Path

from tools.fyers.ist import IST
from tools.fyers.ladder import STEPS
from tools.fyers.masters import NAMES, Master, latest_folder, parse
from tools.fyers.progress_index import Index, window_of
from tools.fyers.progress_plan import (
    Pending,
    Sources,
    expiry_counts,
    sources,
    split,
    stage_done,
    stage_pending,
)
from tools.fyers.progress_storage import Storage
from tools.fyers.rawstore import RawError, Zstd
from tools.fyers.universe import Stage, stages

SCOPES = ("all", "1", "2", "3", "4", "5")
COARSER_SCOPE = "5"
CALENDAR_FLOOR = date(2015, 1, 1).toordinal()
COARSER_FLOOR = date(2000, 1, 1).toordinal()
RATE_SECONDS = 600
SATURDAY = 5
COARSER = tuple(step.name for step in STEPS[1:])
PARTS = ("done", "pending", "refused", "gaps", "option_gaps")
FAILING = "failing"


def plan_day(out: Path, index: Index, now: datetime) -> date:
    try:
        return date.fromisoformat(
            json.loads((out / "_state" / "run.json").read_text())["date"]
        )
    except (OSError, ValueError, KeyError, TypeError):
        pass
    if index.newest_spot_day:
        return date.fromordinal(index.newest_spot_day + 1)
    return now.astimezone(IST).date()


def owners(chosen: tuple[Stage, ...]) -> dict[str, str]:
    found = {}
    for stage in reversed(chosen):
        found.update({s: str(stage.number) for s in stage.spots})
        found.update({f"{u}/": str(stage.number) for u in stage.underlyings})
    return found


class Days:
    def __init__(self, base: int, last: int) -> None:
        self.base, self.size = base, last - base + 1
        self.diff = {
            (s, p): [0] * (self.size + 1) for s in SCOPES for p in (*PARTS, FAILING)
        }

    def add(self, scope: str | None, part: str, first: int, last: int, n: int) -> None:
        a, b = max(first, self.base) - self.base, min(last - self.base, self.size - 1)
        if a > b or n == 0:
            return
        for name in ("all", scope) if scope else ("all",):
            self.diff[(name, part)][a] += n
            self.diff[(name, part)][b + 1] -= n

    def totals(self, scope: str, part: str) -> list[int]:
        found, running = [], 0
        for step in self.diff[(scope, part)][: self.size]:
            running += step
            found.append(running)
        return found


def state(
    day: int, done: int, pending: int, failing: int, no_session: frozenset[int]
) -> str:
    if date.fromordinal(day).weekday() >= SATURDAY:
        return "."
    if day in no_session:
        return "h"
    if pending and failing == pending:
        return "f"
    if done and not pending:
        return "c"
    if done:
        return "p"
    return "n" if pending else "."


class Progress:
    def __init__(self, out: Path, codec_factory=Zstd) -> None:
        self.out = out
        self.codec_factory = codec_factory
        self.index = Index(out)
        self.masters_held: tuple[Path | None, dict[str, Master], dict] = (None, {}, {})
        self.counts: tuple[tuple[float, str, int], ...] = ()
        self.storage = Storage(out)

    def requests(self, now: datetime) -> dict | None:
        try:
            held = json.loads((self.out / "_state" / "requests.json").read_text())
            day, count = str(held["date"]), int(held["count"])
        except (OSError, ValueError, KeyError, TypeError):
            return None
        at = now.timestamp()
        kept = tuple(
            c for c in self.counts if c[1] == day and at - c[0] <= RATE_SECONDS
        )
        self.counts = (*kept, (at, day, count))
        minutes = (at - self.counts[0][0]) / 60
        rate = (count - self.counts[0][2]) / minutes if minutes >= 1 else None
        return {
            "date": day,
            "today": count,
            "per_minute": None if rate is None else round(rate),
            "over_minutes": round(minutes, 1),
        }

    def codec(self, problems: list[str]):
        try:
            return self.codec_factory()
        except RawError as error:
            problems.append(f"{error}: the masters and lists are unread")
            return None

    def masters(
        self, plan: date, codec, problems: list[str]
    ) -> tuple[str | None, dict]:
        root = self.out / "_raw"
        folder = root / "masters" / plan.isoformat()
        folder = folder if folder.is_dir() else latest_folder(root)
        if folder is None or codec is None:
            problems.append(
                "No symbol masters under _raw/masters: stages 2 to 4 and the live "
                "contracts are unknown until python3 -m tools.fyers masters runs"
            )
            return None, {}
        if self.masters_held[0] != folder:
            found = {}
            for name in NAMES:
                path = Path(folder) / f"{name}.csv{codec.suffix}"
                if path.is_file():
                    found[name] = parse(codec.decompress(path.read_bytes()).decode())
            self.masters_held = (folder, found, split(found))
        return Path(folder).name, self.masters_held[1]

    def snapshot(self, now: datetime) -> dict:
        self.index.refresh()
        problems: list[str] = []
        codec = self.codec(problems)
        plan = plan_day(self.out, self.index, now)
        masters_day, masters = self.masters(plan, codec, problems)
        chosen = stages(masters)
        read = (lambda path: codec.decompress(path.read_bytes())) if codec else None
        minis = self.masters_held[2] if masters else {}
        src = sources(self.index, minis, plan, read or unreadable)
        pending = {str(s.number): stage_pending(src, s) for s in chosen}
        summary = [summarise(s, src, pending[str(s.number)]) for s in chosen]
        coarser = self.index.coarser_failing(plan)
        summary.append(coarser_summary(self.index, chosen, coarser))
        return {
            "at": now.astimezone(IST).isoformat(timespec="seconds"),
            "plan_day": plan.isoformat(),
            "masters": masters_day,
            "problems": problems,
            "stages": summary,
            "total": total(summary),
            "current": next((n for n, items in pending.items() if items), "all"),
            "requests": self.requests(now),
            "storage": self.storage.latest,
            "storage_failed": self.storage.failed,
            **self.calendar(plan, chosen, pending, coarser),
        }

    def calendar(
        self,
        plan: date,
        chosen,
        pending: dict[str, list[Pending]],
        coarser_failing: list[str],
    ) -> dict:
        firsts = [w.first for s in self.index.series.values() for w in s.kept]
        firsts += [p.first for items in pending.values() for p in items]
        last = plan.toordinal() - 1
        start_day = max(CALENDAR_FLOOR, min(firsts, default=last))
        coarser = self.index.coarser_windows
        if coarser:
            oldest = max(COARSER_FLOOR, min(w.first for w in coarser))
            start_day = min(start_day, oldest)
        start = date.fromordinal(start_day)
        days = Days(start.replace(day=1).toordinal(), last)
        scope_of = owners(chosen)
        for symbol, series in self.index.series.items():
            scope = scope_of.get(f"{series.owner}/" if series.place else symbol)
            for window in series.kept:
                days.add(scope, "done", window.first, window.last, 1)
        for window in coarser:
            days.add(COARSER_SCOPE, "done", window.first, window.last, 1)
        for key in coarser_failing:
            refused = window_of(key.split("/")[-1])
            if refused is not None:
                days.add(COARSER_SCOPE, "refused", refused.first, refused.last, 1)
        for scope, items in pending.items():
            for item in items:
                days.add(scope, "pending", item.first, item.last, item.cover)
                if item.refused:
                    days.add(scope, "refused", item.first, item.last, item.cover)
                    days.add(scope, FAILING, item.first, item.last, item.cover)
        for part, table in (
            ("gaps", self.index.gaps),
            ("option_gaps", self.index.option_gaps),
        ):
            for owner, counter in table.items():
                for day, n in counter.items():
                    days.add(scope_of.get(owner), part, day, day, n)
        return {
            "first_day": date.fromordinal(days.base).isoformat(),
            "last_day": date.fromordinal(last).isoformat(),
            "scopes": {scope: self.scope(days, scope) for scope in SCOPES},
        }

    def scope(self, days: Days, scope: str) -> dict:
        found = {part: days.totals(scope, part) for part in PARTS}
        counts = zip(found["done"], found["pending"], days.totals(scope, FAILING))
        found["states"] = "".join(
            state(days.base + i, done, pend, fail, self.index.no_session)
            for i, (done, pend, fail) in enumerate(counts)
        )
        return found


def unreadable(path: Path) -> bytes:
    raise OSError(f"{path} needs Python 3.14's compression.zstd")


def summarise(stage: Stage, src: Sources, items: list[Pending]) -> dict:
    done = stage_done(src.index, stage)
    expiries, lists = expiry_counts(src, stage)
    return {
        "number": stage.number,
        "name": stage.name,
        "done": done,
        "planned": done + sum(p.requests for p in items),
        "estimated": any(p.estimated for p in items),
        "refused": sum(p.requests for p in items if p.refused),
        "at_least": False,
        "expiries": expiries,
        "lists": lists,
    }


def coarser_summary(
    index: Index, chosen: tuple[Stage, ...], failing: list[str]
) -> dict:
    done = sum(index.coarser_done.values())
    spots = {s for stage in chosen for s in stage.spots}
    left = sum(
        1 for s in spots for step in COARSER if not index.coarser_done[(s, step)]
    )
    refused = len(failing)
    return {
        "number": 5,
        "name": "coarser steps, before 1 minute starts",
        "done": done,
        "planned": done + refused + left,
        "estimated": True,
        "refused": refused,
        "at_least": True,
        "expiries": 0,
        "lists": 0,
    }


def total(summary: list[dict]) -> dict:
    return {
        "done": sum(s["done"] for s in summary),
        "planned": sum(s["planned"] for s in summary),
        "estimated": any(s["estimated"] for s in summary),
    }
