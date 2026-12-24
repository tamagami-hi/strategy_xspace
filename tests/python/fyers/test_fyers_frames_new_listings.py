from datetime import date

from fyers_chains import Plain, keep_chain, keep_expiries, keep_index, read_chain_day
from fyers_later import (
    cash_row,
    files_of,
    future_row,
    index_row,
    masters_with,
    written,
)
from fyers_wide import MASTERS
from fyers_world import at
from tools.fyers.candles import decode
from tools.fyers.later import Later
from tools.fyers.rawstore import Raw

SBIN, RELIANCE = "NSE:SBIN-EQ", "NSE:RELIANCE-EQ"
NEW, MOVED, DROPPED = "NSE:ATOMBERG-EQ", "NSE:RELIANCE-BE", "NSE:AJPACK-ST"
BEFORE, SINCE = date(2026, 12, 2), date(2026, 12, 7)
WINDOW = (BEFORE, SINCE)
NEW_INDEX = "NSE:NIFTYNEW-INDEX"
FNO = "NSE:DIXON-EQ"
NEAR = date(2026, 12, 8)


def keep_days(raw, symbol, days, price):
    for day in days:
        prices = {at(day, 9, 15): price, at(day, 9, 16): price + 1}
        keep_index(raw, symbol, day, prices)


def cash_world(folder):
    raw = Raw(folder, Plain())
    keep_days(raw, SBIN, WINDOW, 800.0)
    keep_days(raw, RELIANCE, (BEFORE,), 1500.0)
    keep_days(raw, MOVED, (SINCE,), 1510.0)
    keep_days(raw, NEW, (SINCE,), 500.0)
    keep_days(raw, DROPPED, (SINCE,), 90.0)
    return raw


def newest():
    return masters_with(
        [
            cash_row("501", NEW),
            cash_row("502", MOVED),
            index_row("503", NEW_INDEX, "NIFTY NEW"),
            cash_row("504", FNO),
        ],
        (future_row("90002", "NSE:DIXON26DECFUT", "DIXON", "504"),),
    )


def read(path):
    return decode(path.read_bytes(), Plain())


def cells(header, frames):
    fields = ("flags", "open", "high", "low", "close", "volume")
    return {
        (item.symbol, frame.timestamp_unix_ms): [
            getattr(frame, name)[column] for name in fields
        ]
        for frame in frames
        for column, item in enumerate(header.instruments)
    }


def test_an_equity_day_gains_the_new_listings_and_keeps_all_it_held(tmp_path):
    out = tmp_path / "out"
    cash_world(out)
    assert written(out, (3,), WINDOW, into=tmp_path / "old") == 2
    later = Later(newest())
    assert written(out, (3,), WINDOW, later=later, into=tmp_path / "new") == 2
    name = f"1MIN/EQUITY/NSE/2026/{SINCE}.bin"
    header, frames = read(tmp_path / "new" / name)
    assert [i.symbol for i in header.instruments] == [DROPPED, NEW, MOVED, SBIN]
    assert {i.kind for i in header.instruments} == {"equity"}
    old = cells(*read(tmp_path / "old" / name))
    assert {k[0] for k in old} == {SBIN}
    assert old.items() <= cells(header, frames).items()


def test_a_day_before_the_run_date_keeps_its_bytes(tmp_path):
    out = tmp_path / "out"
    cash_world(out)
    written(out, (3,), WINDOW, into=tmp_path / "old")
    written(out, (3,), WINDOW, later=Later(newest()), into=tmp_path / "new")
    name = f"1MIN/EQUITY/NSE/2026/{BEFORE}.bin"
    assert (tmp_path / "new" / name).read_bytes() == (
        tmp_path / "old" / name
    ).read_bytes()


def test_a_new_index_has_a_folder_of_the_name_the_newest_list_gives_it(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_days(raw, NEW_INDEX, (SINCE,), 1000.0)
    keep_days(raw, "NSE:UNNAMED-INDEX", (SINCE,), 2000.0)
    assert written(tmp_path, (2,), WINDOW, later=Later(newest())) == 2
    assert set(files_of(tmp_path)) == {
        f"1MIN/INDEX/NSE/NIFTY_NEW/2026/{SINCE}.bin",
        f"1MIN/INDEX/NSE/UNNAMED-INDEX/2026/{SINCE}.bin",
    }
    header, _ = read(tmp_path / f"1MIN/INDEX/NSE/NIFTY_NEW/2026/{SINCE}.bin")
    assert (header.name, header.instruments[0].kind) == ("NIFTY NEW", "index")


def test_a_stock_that_joined_fno_since_has_its_chain_in_stage_4(tmp_path):
    raw = Raw(tmp_path, Plain())
    keep_days(raw, FNO, (SINCE,), 15_000.0)
    keep_expiries(raw, FNO, [NEAR])
    keep_chain(raw, FNO, "DIXON", NEAR, [14_900, 15_000], (SINCE,))
    assert written(tmp_path, (4,), WINDOW, later=Later(newest())) == 1
    header, _ = read_chain_day(tmp_path, "NSE", "DIXON", SINCE)
    assert (header.spot_symbol, header.atm_strike_paise) == (FNO, 1_500_000)


def test_a_new_index_whose_folder_is_taken_is_named_and_the_rest_written(tmp_path):
    raw = Raw(tmp_path, Plain())
    renamed = "NSE:NIFTYBANKNEW-INDEX"
    keep_days(raw, renamed, (SINCE,), 1000.0)
    keep_days(raw, "NSE:NIFTYBANK-INDEX", (SINCE,), 2000.0)
    lines = []
    later = Later(masters_with([index_row("505", renamed, "BANKNIFTY")]))
    assert written(tmp_path, (2,), WINDOW, later=later, say=lines.append) == 1
    header, _ = read(tmp_path / f"1MIN/INDEX/NSE/BANKNIFTY/2026/{SINCE}.bin")
    assert [i.symbol for i in header.instruments] == ["NSE:NIFTYBANK-INDEX"]
    assert (
        f"INDEX/NSE/BANKNIFTY holds NSE:NIFTYBANK-INDEX; the files of {renamed}"
        " are not written"
    ) in lines


def test_without_the_newest_lists_only_the_run_dates_instruments_are_written(tmp_path):
    cash_world(tmp_path)
    assert written(tmp_path, (3,), WINDOW, masters=MASTERS) == 2
    header, _ = read(tmp_path / f"1MIN/EQUITY/NSE/2026/{SINCE}.bin")
    assert [i.symbol for i in header.instruments] == [SBIN]
