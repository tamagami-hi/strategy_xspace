from datetime import date, timedelta

from tools.fyers.backfill import Backfill
from tools.fyers.fetching import Summary
from tools.fyers.files import read_json
from tools.fyers.ist import day_end, day_start, ist_day, windows
from tools.fyers.ladder import STEPS, Cover, walk
from tools.fyers.universe import stages

DAY = next(step for step in STEPS if step.name == "1DAY")
MINUTES = "1MIN"
SPOT_STAGES = (1, 2, 3)
ONE_DAY = timedelta(days=1)


def minutes_first(record: object) -> int | None:
    if not isinstance(record, dict):
        return None
    for step in record.get("steps", []):
        if not isinstance(step, dict) or step.get("step") != MINUTES:
            continue
        first = step.get("first")
        return first if isinstance(first, int) else None
    return None


class DailyBackfill(Backfill):
    def instrument(self, symbol: str, kind: str, boundary: int) -> list[Cover]:
        if not self.readable(symbol):
            return []
        first = minutes_first(read_json(self.cover_path(kind, "", symbol)))
        fetch = self.fetcher(symbol, "history", {})
        before = walk(DAY, boundary if first is None else first, fetch)
        if first is not None:
            last = ist_day(boundary) - ONE_DAY
            for start, end in windows(ist_day(first), last, DAY.span_days):
                fetch(DAY, day_start(start), day_end(end))
        return [before]

    def run_days(self, numbers: tuple[int, ...], today: date) -> Summary:
        self.today = today
        jobs = [
            (symbol, stage.spot_kind, day_start(today))
            for stage in stages(self.masters)
            if stage.number in numbers
            for symbol in stage.spots
        ]
        self.say(f"Daily candles of {len(jobs)} spots and stocks, to {today - ONE_DAY}")
        self.each(jobs)
        return self.summary
