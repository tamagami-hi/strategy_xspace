from ssp_worker.figures.bars import mean_bars
from ssp_worker.mean_interval import day_interval
from ssp_worker.series import Trades, rupees

NAME = "charts"
TITLES = {"leg": "leg"}


def breakdown_rows(name: str, buckets: list, trades: Trades) -> list[dict]:
    rows = []
    for bucket in sorted(set(buckets)):
        chosen = [place for place, found in enumerate(buckets) if found == bucket]
        mean, low, high = day_interval(
            trades.net[chosen], [trades.dates[place] for place in chosen]
        )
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


def breakdowns(legs: Trades) -> dict[str, list[dict]]:
    numbers = [str(int(value) + 1) for value in legs.leg]
    return {"leg": breakdown_rows("leg", numbers, legs)}


def breakdown_figures(found: dict[str, list[dict]]) -> dict:
    return {
        f"{NAME}_{name}_mean": mean_bars(
            [row["bucket"] for row in rows],
            [rupees(row["mean_net_pnl"]) for row in rows],
            [rupees(row["ci_low"]) for row in rows],
            [rupees(row["ci_high"]) for row in rows],
            f"Mean net P&L per {rows[0]['counted'][:-1]} by {TITLES[name]}, "
            "with its 95% interval clustered by day",
            TITLES[name],
            "₹",
            [f"{row['count']} {row['counted']}, {row['days']} days" for row in rows],
        )
        for name, rows in found.items()
        if rows
    }
