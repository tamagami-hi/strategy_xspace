import pyarrow as pa

from ssp_worker.inputs import read_view
from ssp_worker.series import net_series

FIXTURE = [412_350, -198_700, 0, 251_900, -87_500, 0, 523_000, 166_450]


def test_the_series_is_every_day_but_the_gaps_with_a_removed_day_flat(folder):
    assert net_series(read_view(folder)) == FIXTURE


def test_the_series_is_in_date_order_and_a_kept_unknown_net_stays_unknown(folder):
    view = read_view(folder)
    shuffled = view.daily.take(pa.array([3, 0, 9, 1, 7, 2, 5, 4, 8, 6]))
    nets = shuffled.column("net_pnl").to_pylist()
    nets[1] = None
    unknown = shuffled.set_column(
        shuffled.schema.get_field_index("net_pnl"),
        "net_pnl",
        pa.array(nets, pa.int64()),
    )
    reordered = type(view)(view.record, unknown, view.trades, view.hashes)
    assert net_series(reordered) == [None] + FIXTURE[1:]
