from datetime import datetime

from ssp_worker.figures.bars import mean_bars
from ssp_worker.market_hours import IST
from ssp_worker.mean_interval import mean_interval
from ssp_worker.series import Trades, rupees

NAME = "charts"
BUCKET_MINUTES = 15
TITLES = {"time_of_day": "time of entry, 15 minutes", "leg": "leg"}


def time_bucket(entry_ts: float) -> str:
    moment = datetime.fromtimestamp(entry_ts / 1000, IST)
    minute = moment.minute - moment.minute % BUCKET_MINUTES
    return f"{moment.hour:02d}:{minute:02d}"


def breakdown_rows(name: str, buckets: list, trades: Trades) -> list[dict]:
    rows = []
    for bucket in sorted(set(buckets)):
        chosen = [place for place, found in enumerate(buckets) if found == bucket]
        mean, low, high = mean_interval(trades.net[chosen])
        rows.append(
            {
                "breakdown": name,
                "bucket": bucket,
                "counted": trades.counted,
                "count": len(chosen),
                "days": len({trades.dates[place] for place in chosen}),
                "net_pnl": float(trades.net[chosen].sum()),
                "mean_net_pnl": mean,
                "ci_low": low,
                "ci_high": high,
            }
        )
    return rows


def breakdowns(positions: Trades, legs: Trades) -> dict[str, list[dict]]:
    times = [time_bucket(value) for value in positions.entry_ts]
    numbers = [str(int(value) + 1) for value in legs.leg]
    return {
        "time_of_day": breakdown_rows("time_of_day", times, positions),
        "leg": breakdown_rows("leg", numbers, legs),
    }


def breakdown_figures(found: dict[str, list[dict]]) -> dict:
    return {
        f"{NAME}_{name}_mean": mean_bars(
            [row["bucket"] for row in rows],
            [rupees(row["mean_net_pnl"]) for row in rows],
            [rupees(row["ci_low"]) for row in rows],
            [rupees(row["ci_high"]) for row in rows],
            f"Mean net P&L per {rows[0]['counted'][:-1]} by {TITLES[name]}, "
            "with its 95% interval",
            TITLES[name],
            "₹",
            [f"{row['count']} {row['counted']}, {row['days']} days" for row in rows],
        )
        for name, rows in found.items()
        if rows
    }
