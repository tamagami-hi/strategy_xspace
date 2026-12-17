import json
from datetime import date, datetime

from fyers_chains import read_chain_day
from fyers_wide import (
    EXPIRED_COLUMNS,
    GREEK_COLUMNS,
    GREEK_VALUES,
    GREEKLESS,
    TODAY,
    world,
)
from fyers_world import FIXTURES, minutes, weekdays
from test_fyers_cli import NOW, Plain, Run
from tools.fyers.candles import (
    FLAG_DELTA,
    FLAG_GAMMA,
    FLAG_IV,
    FLAG_THETA,
    FLAG_VEGA,
)
from tools.fyers.ist import IST, day_end, day_start
from tools.fyers.rawstore import Raw
from tools.fyers.transport import Reply

EXPIRED = "/data/history/fno/expired/historical-data"
GREEKS = FLAG_IV | FLAG_DELTA | FLAG_GAMMA | FLAG_THETA | FLAG_VEGA
NULL = "NSE:NIFTY26D0125000CE"
ODD_WEEKLY, WEEKLY = "NSE:NIFTY26129", "NSE:NIFTY26D09"
LIVE = (f"{WEEKLY}25000CE", f"{WEEKLY}25000PE")
LISTED = (date(2026, 11, 10), date(2026, 12, 2))
AFTER_EXPIRY = datetime(2026, 12, 17, 18, 0, tzinfo=IST)
ON_EXPIRY = datetime(2026, 12, 9, 18, 0, tzinfo=IST)
NULL_DAY = date(2026, 11, 26)
LIVE_DAY = date(2026, 12, 2)
AGAIN = "1MIN/expired-greeks-again/"


def fyers_now_serves(*live):
    wide = world()
    listed = minutes(weekdays(LISTED[0], date(2026, 12, 9)))
    wide.expired.update({(symbol, "1"): listed for symbol in live})
    return wide


def weekly_masters(run):
    run.masters()
    master = (FIXTURES / "master_NSE_FO.csv").read_text()
    weekly = master.replace(ODD_WEEKLY, WEEKLY).encode()
    Raw(run.out, Plain()).keep_file(f"masters/{TODAY}/NSE_FO", ".csv", weekly)


def downloaded(tmp_path, null=(NULL,)):
    wide = world()
    wide.null_greeks |= set(null)
    wide.history.update({(s, "1"): minutes(weekdays(*LISTED)) for s in LIVE})
    run = Run(tmp_path, send=wide.send)
    run.token()
    weekly_masters(run)
    assert run("download", "--stage", "1") == 0
    return run


def again(run, wide, *argv, now=NOW):
    run.now = now
    run.token(issued=now)
    run.send = wide.send
    run.lines.clear()
    return run("greeks-again", *argv)


def repriced_without_greeks():
    life = minutes(weekdays(date(2026, 11, 11), date(2026, 12, 1)))
    rows = [[t, 20.0, 21.0, 19.0, 20.5, 75, 1500, *GREEKLESS] for t in life]
    body = {"s": "ok", "candles": rows, "columns": EXPIRED_COLUMNS + GREEK_COLUMNS}
    return Reply(200, json.dumps(body))


def asked(wide):
    return [q for path, q in wide.calls if path == EXPIRED]


def chain_day(run, day):
    run.lines.clear()
    assert run("frames", "--stage", "1", "--from", str(day), "--to", str(day)) == 0
    return read_chain_day(run.out, "NSE", "NIFTY", day)


def first_call(run, day):
    _, frames = chain_day(run, day)
    return frames[0].calls.flags[0] & GREEKS, frames[0].calls.iv[0]


def chain_bytes(run, day):
    chain_day(run, day)
    return (run.out / f"1MIN/CHAIN/NSE/NIFTY/{day:%Y}/{day}.bin").read_bytes()


def again_keys(run):
    return [e for e in Raw(run.out, Plain()).entries() if e["key"].startswith(AGAIN)]


def test_a_null_greek_answer_is_asked_once_and_its_new_answer_wins_in_the_chain(
    tmp_path,
):
    run = downloaded(tmp_path)
    assert first_call(run, NULL_DAY) == (0, 0.0)
    wide = world()

    assert again(run, wide) == 0

    mine = asked(wide)
    assert [(q["symbol"], q.get("include_greeks")) for q in mine] == [(NULL, "1")]
    assert [e["key"].split("/")[4] for e in again_keys(run)] == [NULL]
    assert first_call(run, NULL_DAY) == (GREEKS, 17.84)


def test_a_still_null_answer_is_kept_and_changes_nothing_in_the_chain(tmp_path):
    run = downloaded(tmp_path)
    before = chain_bytes(run, NULL_DAY)
    wide = world()
    wide.greeks_replies[NULL] = repriced_without_greeks()

    assert again(run, wide) == 0

    assert [q["symbol"] for q in asked(wide)] == [NULL]
    assert len(again_keys(run)) == 1
    assert chain_bytes(run, NULL_DAY) == before


def test_a_contract_live_at_the_run_date_is_asked_once_expired_after_its_expiry(
    tmp_path,
):
    run = downloaded(tmp_path, null=())
    assert first_call(run, LIVE_DAY) == (0, 0.0)
    held = fyers_now_serves(*LIVE)
    assert again(run, held, now=ON_EXPIRY) == 0
    assert asked(held) == []
    wide = fyers_now_serves(*LIVE)

    assert again(run, wide, now=AFTER_EXPIRY) == 0

    mine = asked(wide)
    assert sorted(q["symbol"] for q in mine) == sorted(LIVE)
    assert {q.get("include_greeks") for q in mine} == {"1"}
    live_windows = {
        e["key"].rsplit("/", 1)[1]
        for e in Raw(run.out, Plain()).entries()
        if e["key"].startswith("1MIN/history-oi/") and LIVE[0] in e["key"]
    }
    assert {f"{q['range_from']}-{q['range_to']}" for q in mine} == live_windows
    assert first_call(run, LIVE_DAY) == (GREEKS, 17.84)


def test_the_old_answers_are_untouched_and_the_new_ones_kept_beside_them(tmp_path):
    run = downloaded(tmp_path)
    raw_root = run.out / "_raw"
    before = {p: p.read_bytes() for p in raw_root.rglob("*") if p.is_file()}
    log = (run.out / "_state/checkpoints.jsonl").read_text()

    assert again(run, fyers_now_serves(*LIVE), now=AFTER_EXPIRY) == 0

    after = {p: p.read_bytes() for p in raw_root.rglob("*") if p.is_file()}
    assert {p: after[p] for p in before} == before
    added = sorted(str(p.relative_to(raw_root)) for p in set(after) - set(before))
    assert len(added) == 3
    assert all(p.startswith("1MIN/expired-greeks-again/") for p in added)
    assert (run.out / "_state/checkpoints.jsonl").read_text().startswith(log)


def test_a_second_run_asks_nothing(tmp_path):
    run = downloaded(tmp_path)
    assert again(run, fyers_now_serves(*LIVE), now=AFTER_EXPIRY) == 0
    nothing = world()
    nothing.calls.clear()

    assert again(run, nothing, now=AFTER_EXPIRY) == 0

    assert asked(nothing) == []
    assert "Greeks asked again: 0 requests" in run.text


def test_the_dry_run_counts_the_requests_without_a_token_and_calls_nothing(tmp_path):
    run = downloaded(tmp_path)
    run.now = AFTER_EXPIRY
    run.send = Run.no_network
    (run.home / "token.json").unlink()
    run.lines.clear()

    assert run("greeks-again", "--dry-run") == 0

    assert "Greeks asked again: 3 requests" in run.text
    assert "1 for answers whose Greeks are all null" in run.text
    assert "2 for contracts kept live at the run date and expired since" in run.text
    assert "Nothing was called." in run.text
    assert again_keys(run) == []


def test_the_chain_and_the_days_narrow_what_is_asked(tmp_path):
    run = downloaded(tmp_path)
    sensex = fyers_now_serves(*LIVE)
    assert again(run, sensex, "--underlying", "SENSEX", now=AFTER_EXPIRY) == 0
    assert asked(sensex) == []
    days = fyers_now_serves(*LIVE)
    span = ("--from", str(LIVE_DAY), "--to", str(LIVE_DAY))

    assert again(run, days, "--underlying", "NIFTY", *span, now=AFTER_EXPIRY) == 0

    assert sorted(q["symbol"] for q in asked(days)) == sorted(LIVE)


def test_an_unknown_chain_or_a_reversed_span_is_refused(tmp_path):
    run = downloaded(tmp_path)
    assert again(run, world(), "--underlying", "NOSUCH") == 1
    assert "no chain named NOSUCH" in run.text
    reversed_span = ("--from", "2026-12-02", "--to", "2026-12-01")
    assert again(run, world(), *reversed_span) == 1
    assert "--from must not be after --to" in run.text


def test_a_failed_re_ask_is_not_kept_and_is_asked_again_on_the_next_run(tmp_path):
    run = downloaded(tmp_path)
    failing = world()
    support = {"s": "error", "code": -99, "message": "Something went wrong."}
    failing.greeks_replies[NULL] = Reply(400, json.dumps(support))
    assert again(run, failing) == 0
    assert again_keys(run) == []
    assert "1 failed" in run.text
    wide = world()

    assert again(run, wide) == 0

    assert [q["symbol"] for q in asked(wide)] == [NULL]
    assert len(again_keys(run)) == 1


def test_a_live_contract_walked_since_with_greeks_is_not_asked_as_live(tmp_path):
    run = downloaded(tmp_path)
    life = minutes(weekdays(LISTED[0], date(2026, 12, 9)))
    rows = [[t, 10.0, 11.0, 9.0, 10.5, 75, 1500, *GREEK_VALUES] for t in life]
    body = {"s": "ok", "candles": rows, "columns": EXPIRED_COLUMNS + GREEK_COLUMNS}
    window = f"{day_start(LISTED[0])}-{day_end(date(2026, 12, 9))}"
    walked = f"1MIN/expired-greeks/NSE:NIFTY50-INDEX/2026-12-09/{LIVE[0]}/{window}"
    Raw(run.out, Plain()).keep(walked, json.dumps(body), "ok", len(rows))
    wide = fyers_now_serves(*LIVE)

    assert again(run, wide, now=AFTER_EXPIRY) == 0

    assert sorted(q["symbol"] for q in asked(wide)) == [NULL, LIVE[1]]
