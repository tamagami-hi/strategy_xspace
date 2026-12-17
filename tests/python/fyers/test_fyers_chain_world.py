import json
import sys
from datetime import date
from pathlib import Path

import pytest
from fyers_chains import NIFTY, Plain, keep_index, read_chain_day
from fyers_wide import GAPPY, MASTERS, SPOT_DAYS, TODAY, world
from fyers_world import at, minutes, weekdays
from tools.fyers.backfill import Backfill
from tools.fyers.candles import (
    FLAG_DELTA,
    FLAG_GAMMA,
    FLAG_IV,
    FLAG_OI,
    FLAG_PRESENT,
    FLAG_THETA,
    FLAG_VEGA,
    FLAG_VOLUME,
    decode,
)
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.frames import write_frames
from tools.fyers.ladder import SAFETY_FLOOR, STEPS, window_start
from tools.fyers.rawstore import Raw

TOKEN = Token("SPXXXXE7-100", "eyJ.access", None, None)
TICKVAULT = Path.home() / "PROJECTS" / "market_data_dwndr" / "backend"
DAY = date(2026, 11, 26)
GREEKS = FLAG_IV | FLAG_DELTA | FLAG_GAMMA | FLAG_THETA | FLAG_VEGA
EVERY = FLAG_PRESENT | FLAG_VOLUME | FLAG_OI | GREEKS
GAPPY_STRIKE = 1
NIFTY_FUTURES = ["2026-09-29", "2026-10-27", "2026-11-24"]
SEPTEMBER = date(2026, 9, 29)
STALE = b"written before a future's listing was known"


class Direct:
    def run(self, call):
        return call()


def listed_world():
    wide = world()
    wide.expiries[NIFTY]["futures"] = NIFTY_FUTURES
    return wide


def walked_back():
    wide = listed_world()
    wide.history[("NSE:NIFTY26DECFUT", "1")] = minutes(SPOT_DAYS)
    return wide


def downloaded(folder, wide=None):
    client = FyersClient((wide or listed_world()).send, TOKEN, Direct())
    Backfill(client, Raw(folder, Plain()), folder, MASTERS, lambda line: None).run(
        (1,), STEPS[:1], TODAY
    )
    return folder


@pytest.fixture
def out(tmp_path):
    return downloaded(tmp_path)


def frames_of(out, first=DAY, last=DAY, say=None, futures_only=False):
    return write_frames(
        Raw(out, Plain()),
        out,
        MASTERS,
        (1,),
        STEPS[0],
        first,
        last,
        Plain(),
        say or (lambda line: None),
        futures_only,
    )


def test_a_day_holds_its_nearest_expirys_listed_strikes_and_its_futures(out):
    assert frames_of(out) == 4
    header, frames = read_chain_day(out, "NSE", "NIFTY", DAY)
    assert (header.expiry_date, header.atm_strike_paise) == ("2026-12-01", 2_500_000)
    assert len(frames) == 375
    assert all(f.strikes == (2_500_000, 2_510_000) for f in frames)
    noon = next(f for f in frames if f.timestamp_unix_ms == at(DAY, 12, 0) * 1000)
    assert noon.calls.flags[GAPPY_STRIKE] == 0
    assert (noon.calls.open[GAPPY_STRIKE], noon.calls.close[GAPPY_STRIKE]) == (0, 0)
    assert noon.puts.flags[GAPPY_STRIKE] == EVERY
    assert frames[0].calls.flags[GAPPY_STRIKE] == EVERY
    assert frames[0].calls.oi[GAPPY_STRIKE] == 1500
    assert frames[0].spot.open == 1000
    futures, _ = decode(
        (out / "1MIN/FUTURES/NSE/NIFTY/2026/2026-11-26.bin").read_bytes(), Plain()
    )
    assert [i.symbol for i in futures.instruments] == ["NSE:NIFTY26DECFUT"]
    assert not (out / "1MIN/FNO").exists()


def test_writing_again_gives_the_same_bytes_and_leaves_no_spill(out):
    frames_of(out)
    path = out / "1MIN/CHAIN/NSE/NIFTY/2026/2026-11-26.bin"
    once = path.read_bytes()
    frames_of(out)
    assert path.read_bytes() == once
    assert not list((out / "_state").glob("spill*/**/*.jsonl"))


@pytest.mark.skipif(not TICKVAULT.is_dir(), reason="tickvault's repository is not here")
def test_tickvaults_scanner_counts_the_chain_and_futures_frames(out):
    sys.path.insert(0, str(TICKVAULT))
    try:
        from app.bin_codec import scan
    finally:
        sys.path.remove(str(TICKVAULT))
    frames_of(out)
    chain = scan.scan_frames(out / "1MIN/CHAIN/NSE/NIFTY/2026/2026-11-26.bin")
    assert (chain.frames, chain.truncated) == (375, False)
    futures = scan.scan_frames(out / "1MIN/FUTURES/NSE/NIFTY/2026/2026-11-26.bin")
    assert (futures.frames, futures.truncated) == (375, False)


def test_iv_and_the_greeks_reach_the_chain_with_their_own_flags(tmp_path):
    wide = world()
    quiet = at(DAY, 10, 0)
    wide.greekless.add(quiet)
    frames_of(downloaded(tmp_path, wide))
    _, frames = read_chain_day(tmp_path, "NSE", "NIFTY", DAY)
    first = frames[0].calls
    assert first.flags[GAPPY_STRIKE] & GREEKS == GREEKS
    assert (first.iv[1], first.delta[1], first.gamma[1]) == (17.84, 0.5127, 0.0006)
    assert (first.theta[1], first.vega[1]) == (-38.52, 4.21)
    still = next(f for f in frames if f.timestamp_unix_ms == quiet * 1000).calls
    assert still.flags[1] & FLAG_PRESENT and still.flags[1] & GREEKS == 0
    assert still.iv[1] == 0.0


def greeks_entry(raw):
    return next(
        e
        for e in raw.entries()
        if f"/{GAPPY}/" in e["key"] and "expired-greeks" in e["key"]
    )


def with_spot(source, fresh):
    raw = Raw(fresh, Plain())
    for entry in source.entries():
        if entry["key"].startswith("1MIN/history/NSE:NIFTY50-INDEX/"):
            raw.keep(entry["key"], source.text(entry["key"]), "ok", entry["candles"])
    return raw


def test_an_answer_with_greeks_is_preferred_to_one_without(out, tmp_path_factory):
    source = Raw(out, Plain())
    greek = greeks_entry(source)
    plain = greek["key"].replace("expired-greeks", "expired")
    body = json.loads(source.text(greek["key"]))
    stripped = {
        **body,
        "columns": body["columns"][:7],
        "candles": [r[:7] for r in body["candles"]],
    }
    fresh = tmp_path_factory.mktemp("kept_before_greeks")
    raw = with_spot(source, fresh)
    raw.keep(plain, json.dumps(stripped), "ok", len(body["candles"]))
    raw.keep(greek["key"], json.dumps(body), "ok", len(body["candles"]))
    frames_of(fresh)
    _, frames = read_chain_day(fresh, "NSE", "NIFTY", DAY)
    assert frames[0].strikes == (2_510_000,)
    assert frames[0].calls.iv[0] == 17.84


def test_a_symbol_with_greeks_in_one_window_and_plain_in_another_writes_both(
    out, tmp_path_factory
):
    source = Raw(out, Plain())
    greek = greeks_entry(source)
    head, window = greek["key"].rsplit("/", 1)
    start = int(window.split("-")[0])
    earlier = f"{window_start(STEPS[0], start - 1, SAFETY_FLOOR)}-{start - 1}"
    august = at(date(2026, 8, 20), 10, 0)
    plain = {
        "s": "ok",
        "columns": ["timestamp", "open", "high", "low", "close", "volume"],
        "candles": [[august, 10.0, 11.0, 9.0, 10.5, 75]],
    }
    refusal = {"s": "refused", "code": -50, "message": "Invalid input"}
    fresh = tmp_path_factory.mktemp("greeks_in_one_window")
    raw = with_spot(source, fresh)
    keep_index(raw, NIFTY, date(2026, 8, 20), {august: 25_000.0})
    raw.keep(greek["key"], source.text(greek["key"]), "ok", greek["candles"])
    raw.keep(f"{head}/{earlier}", json.dumps(refusal), "refused", 0)
    plain_key = f"{head.replace('expired-greeks', 'expired')}/{earlier}"
    raw.keep(plain_key, json.dumps(plain), "ok", 1)
    frames_of(fresh, date(2026, 8, 20), DAY)
    for day, iv in ((date(2026, 8, 20), 0.0), (DAY, 17.84)):
        _, frames = read_chain_day(fresh, "NSE", "NIFTY", day)
        calls = next(f for f in frames if f.calls.flags[0]).calls
        assert calls.flags[0] & FLAG_PRESENT and calls.iv[0] == iv


def test_an_answer_the_frames_cannot_read_is_refused_with_a_message(out):
    raw = Raw(out, Plain())
    entry = greeks_entry(raw)
    body = json.loads(raw.text(entry["key"]))
    body["candles"][0] = body["candles"][0][:3]
    raw.keep(entry["key"], json.dumps(body), "ok", len(body["candles"]))
    said = []
    frames_of(out, say=said.append)
    assert any(entry["key"] in line and "refused" in line for line in said)
    _, frames = read_chain_day(out, "NSE", "NIFTY", DAY)
    assert frames[0].strikes == (2_500_000, 2_510_000)
    assert {f.calls.flags[GAPPY_STRIKE] for f in frames} == {0}
    assert frames[0].calls.flags[0] == EVERY


def futures_day(out, day):
    path = out / f"1MIN/FUTURES/NSE/NIFTY/{day:%Y}/{day}.bin"
    if not path.exists():
        return None
    header, frames = decode(path.read_bytes(), Plain())
    return [i.symbol for i in header.instruments], len(frames)


def test_a_live_future_is_written_only_after_its_third_earlier_monthly_expiry(
    tmp_path,
):
    out = downloaded(tmp_path, walked_back())
    frames_of(out, date(2026, 9, 28), date(2026, 10, 1))
    assert futures_day(out, date(2026, 9, 28)) is None
    assert futures_day(out, SEPTEMBER) is None
    assert futures_day(out, date(2026, 9, 30)) == (["NSE:NIFTY26DECFUT"], 375)


def test_weekly_futures_expiries_do_not_move_a_monthly_futures_listing(tmp_path):
    wide = walked_back()
    weeklies = ["2026-11-03", "2026-11-10", "2026-11-17"]
    wide.expiries[NIFTY]["futures"] = sorted(NIFTY_FUTURES + weeklies)
    out = downloaded(tmp_path, wide)
    frames_of(out, SEPTEMBER, date(2026, 9, 30))
    assert futures_day(out, SEPTEMBER) is None
    assert futures_day(out, date(2026, 9, 30)) == (["NSE:NIFTY26DECFUT"], 375)


def test_a_future_back_in_f_and_o_is_written_from_its_last_month_without_one(
    tmp_path,
):
    wide = walked_back()
    wide.history[("NSE:NIFTY26DECFUT", "1")] = minutes(
        weekdays(date(2026, 8, 3), date(2026, 12, 2))
    )
    wide.expiries[NIFTY]["futures"] = ["2026-08-25", *NIFTY_FUTURES[1:]]
    out = downloaded(tmp_path, wide)
    frames_of(out, date(2026, 8, 31), date(2026, 9, 1))
    assert futures_day(out, date(2026, 8, 31)) is None
    assert futures_day(out, date(2026, 9, 1)) == (["NSE:NIFTY26DECFUT"], 375)


def test_a_pass_removes_the_futures_day_files_it_no_longer_writes(tmp_path):
    out = downloaded(tmp_path, walked_back())
    folder = out / "1MIN/FUTURES/NSE/NIFTY/2026"
    folder.mkdir(parents=True)
    for day in ("2026-09-25", "2026-09-29"):
        (folder / f"{day}.bin").write_bytes(STALE)
    said = []
    frames_of(out, date(2026, 9, 28), date(2026, 10, 1), said.append)
    assert not (folder / "2026-09-29.bin").exists()
    assert (folder / "2026-09-25.bin").read_bytes() == STALE
    assert any("1 futures day file" in line for line in said)


def day_files(out):
    return {
        str(p.relative_to(out)): p.read_bytes() for p in (out / "1MIN").rglob("*.bin")
    }


def test_a_futures_only_pass_writes_the_same_futures_files_and_nothing_else(
    tmp_path, tmp_path_factory
):
    full = downloaded(tmp_path, walked_back())
    frames_of(full, date(2026, 9, 28), DAY)
    alone = downloaded(tmp_path_factory.mktemp("futures_only"), walked_back())
    listed = len(weekdays(date(2026, 9, 30), DAY))
    assert frames_of(alone, date(2026, 9, 28), DAY, futures_only=True) == listed
    futures = {k: v for k, v in day_files(full).items() if "/FUTURES/" in k}
    assert len(futures) == listed
    assert day_files(alone) == futures
