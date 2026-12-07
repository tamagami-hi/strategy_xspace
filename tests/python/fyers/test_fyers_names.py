import json
from datetime import date
from decimal import Decimal

import pytest
from fyers_wide import MASTERS
from fyers_world import FIXTURES
from tools.fyers.names import (
    folder_name,
    index_name,
    monthly_code,
    option_parts,
    root_of,
    weekly_code,
)
from tools.fyers.rawstore import relative

ON_DISK = json.loads((FIXTURES / "folders_on_disk.json").read_text())


@pytest.mark.parametrize(
    ("day", "code"),
    [
        (date(2020, 1, 8), "20108"),
        (date(2020, 10, 8), "20O08"),
        (date(2020, 11, 5), "20N05"),
        (date(2020, 12, 10), "20D10"),
        (date(2023, 8, 11), "23811"),
    ],
)
def test_weekly_codes_follow_fyers_symbology(day, code):
    assert weekly_code(day) == code


def test_monthly_codes_follow_fyers_symbology():
    assert monthly_code(date(2025, 3, 27)) == "25MAR"


@pytest.mark.parametrize(
    ("symbol", "root", "expiry", "parts"),
    [
        ("NSE:NIFTY2010811000CE", "NIFTY", date(2020, 1, 8), (Decimal(11000), "CE")),
        ("NSE:NIFTY20O0811000CE", "NIFTY", date(2020, 10, 8), (Decimal(11000), "CE")),
        ("BSE:SENSEX2381161000CE", "SENSEX", date(2023, 8, 11), (Decimal(61000), "CE")),
        ("NSE:NIFTY25MAR23000PE", "NIFTY", date(2025, 3, 27), (Decimal(23000), "PE")),
        ("NSE:GBPINR20N0580.5PE", "GBPINR", date(2020, 11, 5), (Decimal("80.5"), "PE")),
    ],
)
def test_option_symbols_from_the_docs_give_their_strike_and_side(
    symbol, root, expiry, parts
):
    assert option_parts(symbol, root, expiry) == parts


@pytest.mark.parametrize(
    "symbol",
    [
        "NSE:NIFTYNXT502010811000CE",
        "NSE:NIFTY2011511000CE",
        "NSE:NIFTY20JANFUT",
        "NSE:NIFTY20108NaNCE",
    ],
)
def test_other_symbols_are_not_read_as_the_expirys_options(symbol):
    assert option_parts(symbol, "NIFTY", date(2020, 1, 8)) is None


def test_an_underlyings_root_and_an_indexs_folder_name_come_from_the_masters():
    assert root_of(MASTERS, "NSE:NIFTY50-INDEX") == "NIFTY"
    assert root_of(MASTERS, "BSE:SENSEX-INDEX") == "SENSEX"
    assert root_of(MASTERS, "NSE:SBIN-EQ") == "SBIN"
    assert index_name(MASTERS, "NSE:INDIAVIX-INDEX") == "INDIAVIX"
    assert index_name(MASTERS, "NSE:NIFTYBANK-INDEX") == "BANKNIFTY"
    assert root_of(MASTERS, "NSE:UNKNOWN-EQ") is None


def test_every_folder_already_written_keeps_its_name():
    names = [name for found in ON_DISK.values() for name in found]
    assert len(names) == 61
    assert [folder_name(name) for name in names] == names


@pytest.mark.parametrize(
    ("name", "folder"),
    [
        ("SME IPO", "SME_IPO"),
        ("Nifty200 Alpha 30", "Nifty200_Alpha_30"),
        ("NIFTY OIL AND GAS", "NIFTY_OIL_AND_GAS"),
        ("M&M", "M_M"),
        ("GVT&D", "GVT_D"),
        ("A/B", "A_B"),
        ("X:Y", "X_Y"),
        ("BAJAJ-AUTO", "BAJAJ-AUTO"),
        ("NIFTY50.X", "NIFTY50.X"),
    ],
)
def test_an_unsafe_name_is_written_as_a_readable_safe_folder(name, folder):
    assert folder_name(name) == folder
    assert str(relative(folder, "")) == folder
