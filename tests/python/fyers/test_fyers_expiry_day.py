from datetime import timedelta

from fyers_walls import Plain, Walled, cover_file, refusal, run
from fyers_wide import FIXTURES, MASTERS, TODAY, world
from fyers_world import minutes, weekdays
from tools.fyers.coverage import coverage_record
from tools.fyers.files import write_json
from tools.fyers.ist import day_start, ist_day
from tools.fyers.ladder import Cover
from tools.fyers.masters import parse
from tools.fyers.rawstore import Raw

EXPIRED = "/data/history/fno/expired/historical-data"
HISTORY = "/data/history"
OPTION = "BSE:SENSEX26D0382000PE"
FUTURE = "BSE:SENSEX26DECFUT"
PLACE = "BSE:SENSEX-INDEX/2026-12-03"
OPTION_COVER = (
    "_coverage/option/BSE_SENSEX-INDEX/2026-12-03/BSE_SENSEX26D0382000PE.json"
)
EXPIRES = "1796292000"
INVALID_SYMBOL = {"s": "error", "code": -300, "message": "Invalid symbol provided"}


def expiring_master_text() -> str:
    row = (FIXTURES / "master_BSE_FO.csv").read_text().splitlines()[0]
    put = (
        row.replace("121226120435000", "121226120335001")
        .replace("SENSEX 26 Dec 04 82000 CE", "SENSEX 26 Dec 03 82000 PE")
        .replace("1796378400", EXPIRES)
        .replace("BSE:SENSEX2612482000CE", OPTION)
        .replace(",CE,", ",PE,")
    )
    future = (
        row.replace("121226120435000", "121226120335002")
        .replace("SENSEX 26 Dec 04 82000 CE", "SENSEX 26 DEC FUT")
        .replace(",14,20,", ",11,20,")
        .replace("1796378400", EXPIRES)
        .replace("BSE:SENSEX2612482000CE", FUTURE)
        .replace(",82000.0,CE,", ",0.0,XX,")
    )
    return f"{row}\n{put}\n{future}\n"


def expiring_masters() -> dict:
    return {**MASTERS, "BSE_FO": parse(expiring_master_text())}


def expiring() -> Walled:
    wide = world()
    life = minutes(weekdays(TODAY - timedelta(days=20), TODAY))
    wide.expired.update({(OPTION, "1"): life, (FUTURE, "1"): life})

    def wall(query: dict):
        if "range_from" in query and query["symbol"] in (OPTION, FUTURE):
            return None if "include_oi" in query else refusal(INVALID_SYMBOL)
        return None

    return Walled(wide, wall)


def kept_keys(out) -> set[str]:
    return set(Raw(out, Plain()).done)


def test_a_contract_expiring_on_the_run_date_is_asked_as_expired(tmp_path):
    masters = expiring_masters()
    refused = Cover("1MIN", None, None, (), "refused")
    record = coverage_record(OPTION, "option", "history-oi", [refused], [])
    write_json(tmp_path / OPTION_COVER, record)
    fyers = expiring()
    run(fyers.send, tmp_path, masters=masters)
    assert not [q for p, q in fyers.calls if p == HISTORY and OPTION in q["symbol"]]
    assert not [q for p, q in fyers.calls if p == HISTORY and FUTURE in q["symbol"]]
    expired = {q["symbol"]: q for p, q in fyers.calls if p == EXPIRED}
    assert expired[OPTION]["include_greeks"] == "1"
    assert "include_greeks" not in expired[FUTURE]
    end = day_start(TODAY + timedelta(days=1)) - 1
    assert int(expired[OPTION]["range_to"]) == end
    start = expired[OPTION]["range_from"]
    assert f"1MIN/expired-greeks/{PLACE}/{OPTION}/{start}-{end}" in kept_keys(tmp_path)
    cover = cover_file(tmp_path, OPTION_COVER)
    assert cover["endpoint"] == "expired-greeks"
    assert ist_day(cover["steps"][0]["last"]) == TODAY
    again = expiring()
    run(again.send, tmp_path, masters=masters)
    assert not [q for _, q in again.calls if q.get("symbol") in (OPTION, FUTURE)]


def test_the_keys_already_kept_are_the_same_with_an_expiry_day_contract(tmp_path):
    run(world().send, tmp_path / "before")
    run(expiring().send, tmp_path / "after", masters=expiring_masters())
    before, after = kept_keys(tmp_path / "before"), kept_keys(tmp_path / "after")
    assert before < after
    assert {key.split("/")[-2] for key in after - before} == {OPTION, FUTURE}
