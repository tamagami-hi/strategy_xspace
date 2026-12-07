from datetime import date

from fyers_walls import VIX, run, spot_windows
from fyers_wide import FIXTURES, MASTERS, TODAY, Wide, world
from test_fyers_expiry_day import (
    FUTURE,
    OPTION,
    PLACE,
    expiring,
    expiring_master_text,
    expiring_masters,
)
from test_fyers_progress import on, snapshot, stage
from tools.fyers.files import append_line
from tools.fyers.masters import NAMES

LIVE_WINDOW = spot_windows(1)[0]
DAY_BEFORE_THE_EXPIRED_WALK = date(2026, 8, 25)
FIRST_DAY_OF_THE_EXPIRED_WALK = date(2026, 8, 26)


def vix_served(wide: Wide) -> Wide:
    wide.refuse = {}
    wide.history[(VIX, "1")] = wide.history[("NSE:NIFTY50-INDEX", "1")]
    return wide


def masters_kept(out, bse_fo: str | None = None) -> None:
    folder = out / "_raw" / "masters" / TODAY.isoformat()
    folder.mkdir(parents=True)
    for name in NAMES:
        (folder / f"{name}.csv").write_text(
            (FIXTURES / f"master_{name}.csv").read_text()
        )
    if bse_fo is not None:
        (folder / "BSE_FO.csv").write_text(bse_fo)


def refused_as_live(out) -> None:
    start, end = LIVE_WINDOW
    for symbol in (OPTION, FUTURE):
        key = f"1MIN/history-oi/{PLACE}/{symbol}/{start}-{end}"
        message = "Invalid symbol provided"
        line = {"key": key, "code": -300, "message": message}
        append_line(out / "_state" / "errors.jsonl", line)


def kept_expiring(out):
    masters_kept(out, expiring_master_text())
    fyers = expiring()
    vix_served(fyers.wide)
    run(fyers.send, out, masters=expiring_masters())
    return out


def test_a_contract_kept_on_the_expired_endpoint_counts_as_kept(tmp_path):
    before = snapshot(kept_expiring(tmp_path))
    refused_as_live(tmp_path)
    after = snapshot(tmp_path)
    assert stage(after, 1)["refused"] == stage(before, 1)["refused"]
    assert stage(after, 1)["planned"] == stage(before, 1)["planned"]
    assert stage(after, 1)["refused"] == 0
    assert on(after, "1", DAY_BEFORE_THE_EXPIRED_WALK, "pending") == 0


def test_an_expiry_day_contract_not_kept_yet_is_planned_on_the_expired_walk(
    tmp_path,
):
    masters_kept(tmp_path, expiring_master_text())
    run(vix_served(world()).send, tmp_path, masters=MASTERS)
    refused_as_live(tmp_path)
    snap = snapshot(tmp_path)
    assert on(snap, "1", DAY_BEFORE_THE_EXPIRED_WALK, "pending") == 0
    assert on(snap, "1", FIRST_DAY_OF_THE_EXPIRED_WALK, "pending") == 2
    assert on(snap, "1", FIRST_DAY_OF_THE_EXPIRED_WALK, "refused") == 0
