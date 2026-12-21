from datetime import date, datetime

from fyers_wide import TODAY, world
from fyers_world import FIXTURES, minutes, weekdays
from test_fyers_cli import Plain, Run
from tools.fyers.ist import IST, day_end, day_start
from tools.fyers.rawstore import Raw

EXPIRED = "/data/history/fno/expired/historical-data"
EXPIRIES = "/data/history/fno/expired/expiry-dates"
HISTORY = "/data/history"
NIFTY = "NSE:NIFTY50-INDEX"
WEEKLY = ("NSE:NIFTY2612925000CE", "NSE:NIFTY2612925000PE")
MONTHLY = "NSE:NIFTY26DECFUT"
REFUSED = "NSE:INDIAVIX-INDEX"
NEW_DAY = date(2026, 12, 11)
AFTER_CLOSE = datetime(2026, 12, 11, 20, 0, tzinfo=IST)
IN_MARKET = datetime(2026, 12, 11, 14, 0, tzinfo=IST)
FIRST = day_start(TODAY)
SPOTS = weekdays(date(2026, 9, 1), NEW_DAY)


def later_world():
    wide = world()
    wide.history.update({(NIFTY, "1"): minutes(SPOTS), (MONTHLY, "1"): minutes(SPOTS)})
    wide.expired.update(
        {(s, "1"): minutes(weekdays(TODAY, date(2026, 12, 9))) for s in WEEKLY}
    )
    wide.expiries[NIFTY]["options"].append("2026-12-09")
    wide.contracts[(NIFTY, "2026-12-09")] = {"futures": [], "options": list(WEEKLY)}
    return wide


def downloaded(tmp_path):
    run = Run(tmp_path, send=world().send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 0
    return run


def on(run, now):
    run.now = now
    run.token(issued=now)
    raw = Raw(run.out, Plain())
    for path in sorted(FIXTURES.glob("master_*.csv")):
        name = path.stem.removeprefix("master_")
        raw.keep_file(f"masters/{now.date()}/{name}", ".csv", path.read_bytes())


def topped(run, now=AFTER_CLOSE, *argv):
    on(run, now)
    wide = later_world()
    run.send = wide.send
    run.lines.clear()
    assert run("topup", "--stage", "1", *argv) == 0, run.text
    return wide


def asked(wide, path, symbol):
    return [
        (int(q["range_from"]), int(q["range_to"]))
        for p, q in wide.calls
        if p == path and q.get("symbol") == symbol
    ]


def test_a_spot_and_a_live_contract_are_asked_once_from_the_first_day_not_held(
    tmp_path,
):
    run = downloaded(tmp_path)
    wide = topped(run)
    window = [(FIRST, day_end(NEW_DAY))]
    assert asked(wide, HISTORY, NIFTY) == window
    assert asked(wide, HISTORY, MONTHLY) == window


def test_a_contract_expired_since_is_asked_from_the_expired_route_up_to_its_expiry(
    tmp_path,
):
    run = downloaded(tmp_path)
    wide = topped(run)
    window = [(FIRST, day_end(date(2026, 12, 9)))]
    assert [asked(wide, EXPIRED, s) for s in WEEKLY] == [window, window]
    assert [asked(wide, HISTORY, s) for s in WEEKLY] == [[], []]


def test_what_is_held_is_never_asked_again_and_the_next_topup_continues(tmp_path):
    run = downloaded(tmp_path)
    topped(run)
    again = topped(run)
    candles = {q["symbol"] for p, q in again.calls if p in (HISTORY, EXPIRED)}
    assert candles == {REFUSED}
    monday = topped(run, datetime(2026, 12, 14, 20, 0, tzinfo=IST))
    start = day_end(NEW_DAY) + 1
    assert asked(monday, HISTORY, NIFTY) == [(start, day_end(date(2026, 12, 14)))]


def test_before_the_day_is_over_its_candles_are_left_for_the_next_topup(tmp_path):
    run = downloaded(tmp_path)
    wide = topped(run, IN_MARKET)
    assert asked(wide, HISTORY, NIFTY) == [(FIRST, day_end(date(2026, 12, 10)))]


def test_the_run_date_of_the_backfill_and_its_coverage_stay_as_they_were(tmp_path):
    run = downloaded(tmp_path)
    covers = {p: p.read_bytes() for p in (run.out / "_coverage").rglob("*.json")}
    pinned = (run.out / "_state/run.json").read_bytes()
    topped(run)
    assert (run.out / "_state/run.json").read_bytes() == pinned
    assert {
        p: p.read_bytes() for p in (run.out / "_coverage").rglob("*.json")
    } == covers


def test_a_dry_run_counts_the_requests_and_calls_nothing(tmp_path):
    run = downloaded(tmp_path)
    on(run, AFTER_CLOSE)
    run.send = run.no_network
    run.lines.clear()
    assert run("topup", "--stage", "1", "--dry-run") == 0
    assert "Nothing was called" in run.text
    assert "2026-12-11" in run.text


def test_masters_older_than_the_day_are_refused(tmp_path):
    run = downloaded(tmp_path)
    run.now = AFTER_CLOSE
    run.token(issued=AFTER_CLOSE)
    run.send = run.no_network
    run.lines.clear()
    assert run("topup", "--stage", "1") == 1
    assert "python -m tools.fyers masters" in run.text


def test_the_new_days_reach_the_day_files_and_the_old_ones_stay(tmp_path):
    run = downloaded(tmp_path)
    held = str(date(2026, 12, 2))
    assert run("frames", "--stage", "1", "--from", held, "--to", held) == 0
    before = (run.out / f"1MIN/INDEX/NSE/NIFTY/2026/{held}.bin").read_bytes()
    topped(run)
    assert (
        run("frames", "--stage", "1", "--from", str(TODAY), "--to", str(NEW_DAY)) == 0
    )
    written = sorted(p.stem for p in (run.out / "1MIN/INDEX/NSE/NIFTY/2026").iterdir())
    assert written == [held, *(str(d) for d in weekdays(TODAY, NEW_DAY))]
    assert (run.out / f"1MIN/INDEX/NSE/NIFTY/2026/{held}.bin").read_bytes() == before


def test_greeks_again_still_asks_the_older_windows_of_a_topped_contract(tmp_path):
    run = downloaded(tmp_path)
    topped(run)
    run.send = run.no_network
    run.lines.clear()
    assert run("greeks-again", "--stage", "1", "--dry-run") == 0
    assert "2 for contracts kept live" in run.text


def test_expired_dates_are_asked_only_up_to_yesterday_as_fyers_takes_them(tmp_path):
    run = downloaded(tmp_path)
    wide = topped(run)
    ranges = {(q["range_from"], q["range_to"]) for p, q in wide.calls if p == EXPIRIES}
    assert ranges == {("2026-12-03", "2026-12-10")}
