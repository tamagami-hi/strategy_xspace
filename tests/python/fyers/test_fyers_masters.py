from datetime import date
from decimal import Decimal

from fyers_world import FIXTURES
from tools.fyers.masters import INDEX, NAMES, OPTIDX, parse, url_of


def master(name: str):
    return parse((FIXTURES / f"master_{name}.csv").read_text())


def test_the_masters_are_fyers_public_csvs_per_segment():
    assert [url_of(n) for n in NAMES] == [
        "https://public.fyers.in/sym_details/NSE_CM.csv",
        "https://public.fyers.in/sym_details/BSE_CM.csv",
        "https://public.fyers.in/sym_details/NSE_FO.csv",
        "https://public.fyers.in/sym_details/BSE_FO.csv",
        "https://public.fyers.in/sym_details/MCX_COM.csv",
    ]


def test_a_cash_master_gives_each_listing_by_its_documented_columns():
    cash = master("NSE_CM")
    first = cash.listings[0]
    assert (first.symbol, first.kind, first.underlying, first.token) == (
        "NSE:NIFTY50-INDEX",
        INDEX,
        "NIFTY",
        "101000000026000",
    )
    assert first.expiry is None and first.strike is None and first.side == "XX"


def test_a_row_too_short_to_read_is_skipped_and_counted():
    cash = master("NSE_CM")
    assert cash.skipped == 1
    assert len(cash.listings) == 6


def test_an_fo_master_gives_expiry_strike_side_and_the_underlyings_token():
    option = master("NSE_FO").listings[0]
    assert option.symbol == "NSE:NIFTY2612925000CE"
    assert option.kind == OPTIDX
    assert option.expiry == date(2026, 12, 9)
    assert option.strike == Decimal(25000)
    assert option.side == "CE"
    assert option.underlying_token == "101000000026000"


def test_a_header_row_is_read_as_a_header():
    text = "Fytoken,Symbol Details\n" + (FIXTURES / "master_BSE_CM.csv").read_text()
    assert len(parse(text).listings) == 2
    assert parse(text).skipped == 0


def test_an_expiry_written_as_a_date_reads_the_same():
    row = (
        (FIXTURES / "master_BSE_FO.csv").read_text().replace("1796378400", "2026-12-04")
    )
    assert parse(row).listings[0].expiry == date(2026, 12, 4)
