from collections.abc import Callable
from dataclasses import dataclass, replace
from datetime import date
from pathlib import Path

from tools.fyers.chain import listed_expiries, read_kept
from tools.fyers.expiries import digest_of
from tools.fyers.files import read_json, write_json
from tools.fyers.groups import FUTURES, Group
from tools.fyers.ist import days, ist_day
from tools.fyers.kept import Kept, inside
from tools.fyers.ladder import Step
from tools.fyers.rawstore import Raw, relative

RECORDS = "left"
Range = tuple[date, date]


@dataclass(frozen=True)
class LeftRecord:
    out: Path
    group: Group
    step: Step
    suffix: str
    window: Range
    answers: dict

    @property
    def path(self) -> Path:
        place = f"{RECORDS}/{self.group.exchange}/{self.group.folder}"
        return self.out / "_state" / relative(place, ".json")

    def files(self, span: Range) -> int:
        kinds = (self.group, replace(self.group, segment=FUTURES))
        return sum(
            kind.path(self.out, self.step, day, self.suffix).is_file()
            for kind in kinds
            for day in days(*span)
        )

    def current(self) -> int | None:
        kept = read_json(self.path)
        if kept is None or kept["answers"] != self.answers:
            return None
        first, last = (date.fromisoformat(kept[name]) for name in ("from", "to"))
        if first > self.window[0] or last < self.window[1]:
            return None
        return kept["files"] if self.files((first, last)) == kept["files"] else None

    def keep(self) -> None:
        first, last = self.window
        kept = {
            "answers": self.answers,
            "from": f"{first}",
            "to": f"{last}",
            "files": self.files(self.window),
        }
        write_json(self.path, kept)


def traded(raw: Raw, index: list[Kept]) -> Range | None:
    held = [k for k in index if k.expiry is not None and raw.candles(k.key) > 0]
    if not held:
        return None
    return ist_day(min(k.start for k in held)), max(k.expiry for k in held)


def record_for(
    raw: Raw,
    out: Path,
    group: Group,
    index: list[Kept],
    step: Step,
    asked: Range,
    suffix: str,
    say: Callable[[str], None],
) -> LeftRecord | None:
    span = traded(raw, index)
    if span is None or span[0] > asked[1] or span[1] < asked[0]:
        return None
    window = (max(asked[0], span[0]), min(asked[1], span[1]))
    options, _ = listed_expiries(raw, group.underlying, say)
    read = read_kept(raw, group, index, window, lambda line: None)
    known = sorted(options - read.expiries.gone.keys())
    answers = {
        "digest": digest_of(raw, span[1], inside(read.mine, *span)),
        "expiries": [f"{day}" for day in known if day <= span[1]],
    }
    return LeftRecord(out, group, step, suffix, window, answers)
