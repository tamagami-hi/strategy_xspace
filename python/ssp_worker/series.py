from ssp_worker.inputs import View

GAPS = ("no_data", "axis_untrusted")


def net_series(view: View) -> list[int | None]:
    daily = view.daily
    days = sorted(
        zip(
            daily.column("date").to_pylist(),
            daily.column("status").to_pylist(),
            daily.column("kept").to_pylist(),
            daily.column("net_pnl").to_pylist(),
        )
    )
    return [net if kept else 0 for _, status, kept, net in days if status not in GAPS]
