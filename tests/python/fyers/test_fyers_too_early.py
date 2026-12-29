import json
import os
from datetime import date, datetime

import pytest
import test_fyers_commodities as mcx
import test_fyers_left_fno as left
from fyers_wide import TODAY, world
from fyers_world import minutes, weekdays
from test_fyers_cli import Plain, Run
from test_fyers_topup import EXPIRED, MONTHLY, NIFTY, REFUSED, WEEKLY, on
from tools.fyers.candles import FLAG_PRESENT, decode
from tools.fyers.chainfile import decode_chain
from tools.fyers.ist import IST, day_end, day_start, ist_day
from tools.fyers.rawstore import Raw

WEEK, MONTH = date(2026, 12, 9), date(2026, 12, 29)
BEFORE = date(2026, 12, 8)
NIGHT = datetime(2026, 12, 10, 1, 25, tzinfo=IST)
FILLED = datetime(2026, 12, 10, 16, 0, tzinfo=IST)
CALL, PUT = WEEKLY
STRIKE = ("NSE:NIFTY26D0925000CE", "NSE:NIFTY26D0925000PE")
WHOLE_DAY = (day_start(WEEK), day_end(WEEK))
EARLY = "asked before FYERS had the expiry day"


def market(expiry, until, options=WEEKLY):
    wide = world()
    days = weekdays(date(2026, 9, 1), expiry)
    held = minutes([day for day in days if day <= until])
    for symbol in (NIFTY, "NSE:INDIAVIX-INDEX"):
        wide.history[(symbol, "1")] = minutes(days)
    wide.history[(MONTHLY, "1")] = minutes(days)
    wide.expired.update({(s, "1"): held for s in (*options, MONTHLY)})
    wide.expiries[NIFTY]["options"].append(f"{WEEK}")
    wide.expiries[NIFTY]["futures"] = [f"{MONTH}"]
    wide.contracts[(NIFTY, f"{WEEK}")] = {"futures": [], "options": list(options)}
    wide.contracts[(NIFTY, f"{MONTH}")] = {"futures": [MONTHLY], "options": []}
    return wide


def raw_files(run):
    return {p: p.read_bytes() for p in (run.out / "_raw").rglob("*") if p.is_file()}


def night(run, now, wide, *argv, stage="1"):
    before = raw_files(run)
    on(run, now)
    run.send = wide.send
    run.lines.clear()
    assert run("topup", "--stage", stage, *argv) == 0, run.text
    after = raw_files(run)
    assert {path: after[path] for path in before} == before
    for path in after.keys() - before.keys():
        os.utime(path, (now.timestamp(), now.timestamp()))
    return wide


def asked(wide, symbol):
    return [
        (int(q["range_from"]), int(q["range_to"]))
        for path, q in wide.calls
        if path == EXPIRED and q["symbol"] == symbol
    ]


@pytest.fixture
def run(tmp_path):
    run = Run(tmp_path, send=world().send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 0
    return run


def test_an_expiry_day_fyers_did_not_have_yet_is_asked_again_and_only_that_day(run):
    first = night(run, NIGHT, market(WEEK, BEFORE))
    assert asked(first, CALL) == [(day_start(TODAY), day_end(WEEK))]
    second = night(run, FILLED, market(WEEK, WEEK))
    assert [asked(second, s) for s in WEEKLY] == [[WHOLE_DAY], [WHOLE_DAY]]
    assert all(
        q["include_greeks"] == "1" for p, q in second.calls if q.get("symbol") in WEEKLY
    )
    assert f"2 expired contracts {EARLY}: that day is asked again" in run.lines
    third = night(run, FILLED.replace(day=11, hour=20), market(WEEK, WEEK))
    assert [asked(third, s) for s in WEEKLY] == [[], []]
    assert EARLY not in run.text


def test_an_answer_of_the_night_that_holds_the_expiry_day_is_enough(run):
    night(run, NIGHT, market(WEEK, WEEK))
    again = night(run, FILLED, market(WEEK, WEEK))
    assert [asked(again, s) for s in WEEKLY] == [[], []]


@pytest.mark.parametrize("minute, times", [(59, 1), (60, 0)])
def test_a_contract_that_did_not_trade_is_asked_until_four_the_day_after(
    run, minute, times
):
    late = FILLED.replace(hour=15 + minute // 60, minute=minute % 60)
    night(run, NIGHT.replace(hour=0, minute=5), market(WEEK, BEFORE))
    night(run, late, market(WEEK, BEFORE))
    after = night(run, FILLED.replace(day=11), market(WEEK, BEFORE))
    assert len(asked(after, CALL)) == times
    last = night(run, FILLED.replace(day=14), market(WEEK, BEFORE))
    assert asked(last, CALL) == []


def test_an_empty_answer_for_the_day_alone_hides_nothing_and_stays(run):
    empty = [NIGHT.replace(minute=n) for n in (25, 40, 55)]
    windows = [asked(night(run, now, market(WEEK, BEFORE)), CALL) for now in empty]
    start, end = WHOLE_DAY
    assert windows[1:] == [[(start, end)], [(start + 60, end)]]
    filled = night(run, FILLED, market(WEEK, WEEK))
    assert asked(filled, CALL) == [(start + 120, end)]
    raw = Raw(run.out, Plain())
    held = [e["candles"] for e in raw.entries() if CALL in e["key"]]
    assert held[-3:] == [0, 0, 375]


def test_a_futures_whole_window_is_kept_and_its_expiry_day_asked_beside_it(run):
    now = NIGHT.replace(day=30)
    first = night(run, now, market(MONTH, date(2026, 12, 28)))
    [(begin, end)] = asked(first, MONTHLY)
    assert end == day_end(MONTH) and ist_day(begin) < date(2026, 11, 1)
    second = night(run, now.replace(hour=16), market(MONTH, MONTH))
    assert asked(second, MONTHLY) == [(day_start(MONTH), day_end(MONTH))]
    assert not any(
        "include_greeks" in q for _, q in second.calls if q.get("symbol") == MONTHLY
    )
    third = night(run, now.replace(hour=20), market(MONTH, MONTH))
    assert asked(third, MONTHLY) == []


def test_a_dry_run_counts_them_and_an_unreadable_answer_is_one_of_them(run):
    night(run, NIGHT, market(WEEK, WEEK))
    on(run, FILLED)
    run.lines.clear()
    assert run("topup", "--stage", "1", "--dry-run") == 0
    stage, asks = run.lines[0].split(" ~", 1)
    raw = Raw(run.out, Plain())
    keys = [e["key"] for e in raw.entries() if CALL in e["key"]]
    path = raw.path(keys[-1])
    stamp = path.stat().st_mtime
    path.write_bytes(b'{"s": "ok", "candl')
    os.utime(path, (stamp, stamp))
    run.lines.clear()
    assert run("topup", "--stage", "1", "--dry-run") == 0
    assert run.lines[0] == f"1 expired contract {EARLY}, of all stages: asked again"
    assert run.lines[1].startswith(f"{stage} ~{int(asks.split()[0]) + 1} requests")
    path.unlink()
    assert run("topup", "--stage", "1", "--dry-run") == 0
    assert run.lines[0] in run.lines[1:]


def test_a_topup_to_an_earlier_day_leaves_them_for_the_next(run):
    night(run, NIGHT, market(WEEK, BEFORE))
    earlier = night(run, FILLED, market(WEEK, WEEK), "--to", f"{BEFORE}")
    assert asked(earlier, CALL) == []


def test_another_stage_leaves_them_to_their_own(run):
    night(run, NIGHT, market(WEEK, BEFORE))
    other = night(run, FILLED, market(WEEK, WEEK), stage="2")
    assert asked(other, CALL) == [] and "that day is asked again" not in run.text


def of_night(run, now):
    for path in (run.out / "_raw").rglob("*"):
        os.utime(path, (now.timestamp(), now.timestamp()))


@pytest.mark.parametrize(
    "stage, symbol, expiry",
    [
        (mcx.FUTURES, mcx.NEWER, date(2026, 12, 18)),
        (mcx.OPTIONS, mcx.GONE_OPTION, date(2026, 12, 16)),
    ],
)
def test_a_commoditys_expiry_day_is_asked_again_too(tmp_path, stage, symbol, expiry):
    run = mcx.ready(tmp_path)
    early = mcx.market()
    held = [t for t in early.expired[(symbol, "1")] if ist_day(t) < expiry]
    early.expired[(symbol, "1")] = held
    mcx.topped(run, early, "--stage", stage)
    of_night(run, datetime(expiry.year, 12, expiry.day + 1, 3, 0, tzinfo=IST))
    other = {mcx.FUTURES: mcx.OPTIONS, mcx.OPTIONS: mcx.FUTURES}[stage]
    mcx.topped(run, mcx.market(), "--stage", other)
    assert "that day is asked again" not in run.text
    again = mcx.topped(run, mcx.market(), "--stage", stage)
    assert mcx.asked(again, mcx.EXPIRED, symbol) == [(expiry, expiry)]
    assert not any("include_greeks" in query for _, query in again.calls)
    assert not mcx.asked(
        mcx.topped(run, mcx.market(), "--stage", stage), mcx.EXPIRED, symbol
    )


def left_market(until):
    wide, day = left.market(), "2026-12-24"
    names = ("NSE:ACC26DECFUT", "NSE:ACC26DEC2100CE")
    wide.expiries[left.ACC] = {"options": [day], "futures": [day]}
    wide.contracts[(left.ACC, day)] = {"futures": names[:1], "options": names[1:]}
    held = minutes(weekdays(date(2026, 12, 14), until))
    wide.expired.update({(name, "1"): held for name in names})
    return wide, names


def test_the_contracts_of_a_stock_that_left_are_asked_again_too(tmp_path):
    run = left.ready(tmp_path, now=datetime(2026, 12, 25, 3, 0, tzinfo=IST))
    left.topped(run, left_market(date(2026, 12, 23))[0])
    of_night(run, run.now)
    left.on(run, left.LATER)
    wide, names = left_market(date(2026, 12, 24))
    again = left.topped(run, wide)
    day = date(2026, 12, 24)
    assert [asked(again, n) for n in names] == [[(day_start(day), day_end(day))]] * 2
    assert "2 expired contracts" in run.text


def unconverted(run, *argv):
    run.lines.clear()
    code = run("unconverted", *argv)
    return code, [line for line in run.lines if EARLY in line]


def test_unconverted_names_them_until_the_day_is_asked_again(run, tmp_path):
    night(run, NIGHT, market(WEEK, BEFORE))
    listed = tmp_path / "listed.txt"
    code, named = unconverted(run, "--list", str(listed))
    assert (code, named) == (
        6,
        [f"2 expired contracts {EARLY}, {WEEK} to {WEEK}: topup asks that day again"],
    )
    assert run.lines[-1] == f"  {NIFTY}/{WEEK}/{PUT}"
    assert f"expired contracts {EARLY}\t{NIFTY}/{WEEK}/{CALL}\n" in listed.read_text()
    night(run, FILLED, market(WEEK, WEEK))
    assert unconverted(run)[1] == []


def chain_on(run, day):
    body = (run.out / f"1MIN/CHAIN/NSE/NIFTY/2026/{day}.bin").read_bytes()
    _, frames = decode_chain(body, Plain())
    return [any(flag & FLAG_PRESENT for flag in f.calls.flags) for f in frames]


def candles_on(run, segment, day, symbol):
    path = run.out / f"1MIN/{segment}/NSE/NIFTY/2026/{day}.bin"
    header, frames = decode(path.read_bytes(), Plain())
    names = [item.symbol for item in header.instruments]
    if symbol not in names:
        return 0
    at = names.index(symbol)
    return sum(bool(frame.flags[at] & FLAG_PRESENT) for frame in frames)


def day_files(run, last):
    span = ("--from", f"{TODAY}", "--to", f"{last}")
    for command in (("frames", "--stage", "1"), ("expiries",), ("fno",)):
        assert run(*command, *span) == 0, run.text


def test_the_new_answer_beside_the_old_one_fills_the_day_in_every_day_file(run):
    night(run, NIGHT, market(WEEK, BEFORE, STRIKE))
    day_files(run, WEEK)
    assert not any(chain_on(run, WEEK)) and all(chain_on(run, BEFORE))
    assert candles_on(run, "FNO", BEFORE, STRIKE[0]) == 375
    assert candles_on(run, "FNO", WEEK, STRIKE[0]) == 0
    run.lines.clear()
    day_files(run, WEEK)
    assert "were up to date" in run.text
    night(run, NIGHT.replace(minute=50), market(WEEK, BEFORE, STRIKE))
    night(run, FILLED, market(WEEK, WEEK, STRIKE))
    day_files(run, WEEK)
    assert len(chain_on(run, WEEK)) == 375 and all(chain_on(run, WEEK))
    assert all(chain_on(run, BEFORE))
    for symbol in STRIKE:
        assert candles_on(run, "FNO", WEEK, symbol) == 375
        assert candles_on(run, "FNO", BEFORE, symbol) == 375


def test_unconverted_exits_6_for_them_alone_once_all_is_in_day_files(tmp_path):
    run = Run(tmp_path)
    run.masters()
    (run.out / "_state").mkdir()
    (run.out / "_state" / "run.json").write_text(json.dumps({"date": f"{TODAY}"}))
    night(run, NIGHT, market(WEEK, BEFORE, STRIKE))
    day_files(run, WEEK)
    assert unconverted(run)[0] == 6
    assert run.lines[0].startswith("every raw answer that holds a candle is in")
    night(run, FILLED, market(WEEK, WEEK, STRIKE))
    day_files(run, WEEK)
    assert unconverted(run) == (0, []), run.text


def test_a_futures_expiry_day_reaches_its_day_files_too(run):
    now, before = NIGHT.replace(day=30), date(2026, 12, 28)
    night(run, now, market(MONTH, before))
    day_files(run, MONTH)
    held = [candles_on(run, kind, before, MONTHLY) for kind in ("FNO", "FUTURES")]
    assert held == [375, 375]
    night(run, now.replace(hour=16), market(MONTH, MONTH))
    day_files(run, MONTH)
    for day in (before, MONTH):
        for kind in ("FNO", "FUTURES"):
            assert candles_on(run, kind, day, MONTHLY) == 375, (day, kind)
