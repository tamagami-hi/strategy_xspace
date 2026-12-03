import json
from datetime import date

from fyers_wide import MASTERS, TODAY
from tools.fyers.estimate import list_windows, spot_windows, underlying_count
from tools.fyers.rawstore import Raw


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


def test_a_spot_is_walked_from_yesterday_to_the_documented_minute_start_and_one_empty_window():
    assert spot_windows(TODAY) == 35 + 1


def test_without_lists_the_contracts_are_estimated_from_todays_master():
    count = underlying_count(MASTERS, None, "NSE:SBIN-EQ", TODAY)
    assert count.estimated
    assert "about" in count.detail


def test_with_every_list_kept_the_contracts_are_counted_exactly(tmp_path):
    raw = Raw(tmp_path, Plain())
    floor = date(2018, 10, 10)
    windows = list_windows(floor, TODAY)
    for first, last in windows:
        dates = {
            "options": ["2026-11-24"] if last >= date(2026, 11, 24) else [],
            "futures": [],
        }
        body = {"s": "ok", "data": {"expiry_dates": dates}}
        raw.keep(
            f"lists/expiries/NSE:SBIN-EQ/{first}_{last}", json.dumps(body), "ok", 0
        )
    contracts = {
        "options": ["NSE:SBIN26NOV800CE", "NSE:SBIN26NOV800PE"],
        "futures": ["NSE:SBIN26NOVFUT"],
    }
    body = {"s": "ok", "data": {"contracts": contracts}}
    raw.keep("lists/contracts/NSE:SBIN-EQ/2026-11-24", json.dumps(body), "ok", 3)
    count = underlying_count(MASTERS, raw, "NSE:SBIN-EQ", TODAY)
    assert not count.estimated
    assert count.detail == "3 contracts listed"
    active = 2
    assert count.requests == len(windows) + 1 + 3 + active


def test_kept_lists_set_the_estimate_for_the_expiries_not_yet_listed(tmp_path):
    raw = Raw(tmp_path, Plain())
    expiries = ["2026-11-03", "2026-11-10", "2026-11-17", "2026-11-24"]
    for first, last in list_windows(date(2018, 10, 10), TODAY):
        inside = [e for e in expiries if first <= date.fromisoformat(e) <= last]
        body = {"s": "ok", "data": {"expiry_dates": {"options": inside, "futures": []}}}
        raw.keep(
            f"lists/expiries/NSE:SBIN-EQ/{first}_{last}", json.dumps(body), "ok", 0
        )
    for expiry, size in (("2026-11-17", 3), ("2026-11-24", 5)):
        options = [f"NSE:SBIN{n}CE" for n in range(size)]
        body = {"s": "ok", "data": {"contracts": {"options": options, "futures": []}}}
        raw.keep(f"lists/contracts/NSE:SBIN-EQ/{expiry}", json.dumps(body), "ok", size)
    count = underlying_count(MASTERS, raw, "NSE:SBIN-EQ", TODAY)
    assert count.estimated
    assert count.detail == "about 16 contracts, 2 of 4 expiries listed"
    windows = len(list_windows(date(2018, 10, 10), TODAY))
    active = 2
    assert count.requests == windows + 4 + 16 + active
