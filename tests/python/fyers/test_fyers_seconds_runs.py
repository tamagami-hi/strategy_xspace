import json
from datetime import date

from fyers_seconds import (
    HISTORY,
    NIFTY,
    NOW,
    SENSEX,
    TODAY,
    keep_masters,
    ready,
    seconds,
    world,
)
from test_fyers_cli import Run

from tools.fyers.files import read_lines
from tools.fyers.ist import ist_day
from tools.fyers.masters import BASE
from tools.fyers.transport import NetworkError

PRIME_ENDED = {"s": "error", "code": -50, "message": "5S is not in your plan"}


def test_seconds_refused_outright_say_prime_may_have_ended_and_exit_zero(tmp_path):
    run = ready(tmp_path)
    fake = world()
    fake.refuse_all = PRIME_ENDED

    assert seconds(run, fake) == 0

    asked = [(q["symbol"], ist_day(int(q["range_from"]))) for _, q in fake.calls]
    days = [date(2026, 12, 17), date(2026, 12, 16), date(2026, 12, 15)]
    assert asked == [(NIFTY, d) for d in days] + [(SENSEX, d) for d in days]
    assert "Prime may have ended" in run.text
    assert "5S is not in your plan" in run.text
    edges = read_lines(run.out / "_state" / "5SEC" / "edges.jsonl")
    assert [(e["spot"], e["how"]) for e in edges] == [
        (NIFTY, "outright"),
        (SENSEX, "outright"),
    ]


def test_no_token_exits_three_before_any_call(tmp_path):
    run = Run(tmp_path, now=NOW)
    keep_masters(run)
    fake = world()

    assert seconds(run, fake) == 3

    assert fake.calls == []


def test_a_token_fyers_rejects_exits_three(tmp_path):
    run = ready(tmp_path)
    fake = world()
    fake.token_dead = True

    assert seconds(run, fake) == 3


def test_two_breaches_today_exit_four_before_any_call(tmp_path):
    run = ready(tmp_path)
    limits = run.out / "_state" / "limits.json"
    limits.parent.mkdir(parents=True, exist_ok=True)
    limits.write_text(json.dumps({"date": TODAY.isoformat(), "count": 2}))
    fake = world()

    assert seconds(run, fake) == 4

    assert fake.calls == []


def test_a_network_failure_that_lasts_exits_five(tmp_path):
    run = ready(tmp_path)

    def offline(*_):
        raise NetworkError("GET /data/history failed: no route")

    run.send = offline
    run.now = NOW

    assert run("seconds", "--workers", "1") == 5


def test_masters_missing_today_are_fetched_first_without_a_login(tmp_path):
    run = Run(tmp_path, now=NOW)
    fake = world()

    assert seconds(run, fake, "--dry-run") == 0

    assert [path for path, _ in fake.calls if path.startswith(BASE)] == [
        f"{BASE}/{name}.csv" for name in ("NSE_CM", "BSE_CM", "NSE_FO", "BSE_FO")
    ]
    assert len(fake.calls) == 4
    assert (run.out / "_raw" / "masters" / TODAY.isoformat() / "NSE_FO.csv").is_file()


def test_the_dry_run_counts_the_window_by_weekdays_and_the_masters(tmp_path):
    run = ready(tmp_path)
    fake = world()

    assert seconds(run, fake, "--dry-run", "--per-minute", "300") == 0

    assert fake.calls == []
    assert (
        "NSE:NIFTY50-INDEX: 42 spot days to ask, 2026-11-06 to 2026-12-17; "
        "30 trading days assumed; 4 contracts a day by the 2026-12-18 masters "
        "(2 options of 2026-12-22, 2 futures): 120 contract requests, 1 list request"
    ) in run.text
    assert (
        "BSE:SENSEX-INDEX: 42 spot days to ask, 2026-11-06 to 2026-12-17; "
        "30 trading days assumed; 3 contracts a day by the 2026-12-18 masters "
        "(2 options of 2026-12-24, 1 futures): 90 contract requests, 1 list request"
    ) in run.text
    assert "Total: ~296 requests, ~1 min at 300 a minute." in run.text
    assert "Nothing was called." in run.text


def test_the_dry_run_after_a_whole_run_counts_nothing_left(tmp_path):
    run = ready(tmp_path)
    assert seconds(run, world()) == 0
    fake = world()

    assert seconds(run, fake, "--dry-run") == 0

    assert fake.calls == []
    assert "NSE:NIFTY50-INDEX: 0 spot days to ask, 2026-12-08 to 2026-12-17" in (
        run.text
    )
    assert "7 trading days assumed" in run.text
    assert "Total: ~0 requests" in run.text


def test_only_past_days_are_walked_even_late_in_the_evening(tmp_path):
    late = NOW.replace(hour=23, minute=59)
    run = ready(tmp_path, now=late)
    fake = world()

    assert seconds(run, fake, now=late) == 0

    walked = {ist_day(int(q["range_from"])) for q in fake.asked(HISTORY)}
    assert max(walked) == date(2026, 12, 17)
