from datetime import date

from fyers_world import FIXTURES
from tools.fyers.masters import parse
from tools.fyers.universe import Contract, active_contracts, stages, unmatched

MASTERS = {
    name: parse((FIXTURES / f"master_{name}.csv").read_text())
    for name in ("NSE_CM", "BSE_CM", "NSE_FO", "BSE_FO")
}


def test_the_stages_follow_the_operators_order():
    first, second, third, fourth = stages(MASTERS)
    assert first.spots == (
        "NSE:NIFTY50-INDEX",
        "BSE:SENSEX-INDEX",
        "NSE:INDIAVIX-INDEX",
    )
    assert first.underlyings == ("NSE:NIFTY50-INDEX", "BSE:SENSEX-INDEX")
    assert second.spots == ("NSE:NIFTYBANK-INDEX",)
    assert second.underlyings == ("NSE:NIFTYBANK-INDEX",)
    assert third.spots == ("NSE:RELIANCE-EQ", "NSE:SBIN-EQ")
    assert third.underlyings == ()
    assert fourth.spots == ()
    assert fourth.underlyings == ("NSE:SBIN-EQ",)


def test_without_masters_the_first_stage_is_still_known():
    first, *rest = stages({})
    assert first.spots and first.underlyings
    assert all(not s.spots and not s.underlyings for s in rest)


def test_active_contracts_are_todays_unexpired_ones_of_the_underlying():
    found = active_contracts(MASTERS, "NSE:NIFTY50-INDEX", date(2026, 12, 3))
    assert found == [
        Contract(
            "NSE:NIFTY2612925000CE", "NSE:NIFTY50-INDEX", date(2026, 12, 9), "option"
        ),
        Contract(
            "NSE:NIFTY2612925000PE", "NSE:NIFTY50-INDEX", date(2026, 12, 9), "option"
        ),
        Contract(
            "NSE:NIFTY26DECFUT", "NSE:NIFTY50-INDEX", date(2026, 12, 29), "future"
        ),
    ]
    assert active_contracts(MASTERS, "NSE:NIFTY50-INDEX", date(2026, 12, 10))[
        0
    ].symbol == ("NSE:NIFTY26DECFUT")


def test_bse_contracts_join_their_underlying_by_token():
    found = active_contracts(MASTERS, "BSE:SENSEX-INDEX", date(2026, 12, 3))
    assert [c.symbol for c in found] == ["BSE:SENSEX2612482000CE"]
    assert unmatched(MASTERS) == 0
