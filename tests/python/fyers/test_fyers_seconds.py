from datetime import date, timedelta

from fyers_seconds import (
    CONTRACTS,
    EXPIRED,
    EXPIRY_DATES,
    HISTORY,
    LIVE_NIFTY,
    LIVE_NIFTY_FUTURES,
    LIVE_SENSEX,
    LIVE_SENSEX_FUTURES,
    NIFTY,
    NIFTY_DEC_08,
    NIFTY_DEC_15,
    SENSEX,
    SENSEX_DEC_10,
    SENSEX_DEC_17,
    SENSEX_DEC_FUT,
    TODAY,
    history_days,
    ready,
    seconds,
    world,
)

from tools.fyers.files import read_lines
from tools.fyers.ist import day_start, ist_day

NIFTY_DAYS = [date(2026, 12, d) for d in (8, 9, 11, 14, 15, 16, 17)]
SENSEX_DAYS = [date(2026, 12, d) for d in (8, 9, 10, 11, 14, 15, 16, 17)]


def walked(fake, spot):
    return [
        ist_day(int(q["range_from"]))
        for q in fake.asked(HISTORY)
        if q["symbol"] == spot and "oi_flag" not in q
    ]


def back_from(day, count):
    return [day - timedelta(days=n) for n in range(count)]


def test_the_trading_days_come_from_the_spots_and_the_walk_ends_at_the_refusal(
    tmp_path,
):
    run = ready(tmp_path)
    fake = world()

    assert seconds(run, fake) == 0

    assert walked(fake, NIFTY) == back_from(date(2026, 12, 17), 11)
    assert walked(fake, SENSEX) == back_from(date(2026, 12, 17), 11)
    future = LIVE_NIFTY_FUTURES[date(2026, 12, 29)]
    assert history_days(fake, future) == NIFTY_DAYS
    edges = read_lines(run.out / "_state" / "5SEC" / "edges.jsonl")
    assert [e for e in edges if e["spot"] == NIFTY] == [
        {
            "on": "2026-12-18",
            "spot": NIFTY,
            "how": "refused",
            "day": "2026-12-07",
            "oldest": "2026-12-08",
            "trading_days": 7,
            "code": -50,
            "message": "Invalid input",
        }
    ]
    assert "NSE:NIFTY50-INDEX: 7 trading days from 2026-12-08 to 2026-12-17" in (
        run.text
    )
    assert "weekdays without candles: 2026-12-10" in run.text


def test_each_day_asks_its_nearest_expirys_strikes_and_the_futures_live_then(
    tmp_path,
):
    run = ready(tmp_path)
    fake = world()

    assert seconds(run, fake) == 0

    for symbol in LIVE_NIFTY[date(2026, 12, 22)]:
        assert history_days(fake, symbol) == [date(2026, 12, 16), date(2026, 12, 17)]
    for symbol in NIFTY_DEC_08:
        assert history_days(fake, symbol) == [date(2026, 12, 8)]
    for symbol in NIFTY_DEC_15:
        assert history_days(fake, symbol) == NIFTY_DAYS[1:5]
    for symbol in SENSEX_DEC_10:
        assert history_days(fake, symbol) == SENSEX_DAYS[:3]
    for symbol in SENSEX_DEC_17:
        assert history_days(fake, symbol) == SENSEX_DAYS[3:]
    for symbol in LIVE_SENSEX[date(2026, 12, 24)]:
        assert history_days(fake, symbol) == []
    assert history_days(fake, SENSEX_DEC_FUT) == SENSEX_DAYS[:3]
    assert history_days(fake, LIVE_SENSEX_FUTURES[date(2027, 1, 28)]) == SENSEX_DAYS

    live = [q for q in fake.asked(HISTORY) if q["symbol"] not in (NIFTY, SENSEX)]
    assert live and all(q["oi_flag"] == "1" for q in live)
    options = [q for q in fake.asked(EXPIRED) if q["symbol"] != SENSEX_DEC_FUT]
    assert options and all(
        q["include_oi"] == "1" and q["include_greeks"] == "1" for q in options
    )
    futures = [q for q in fake.asked(EXPIRED) if q["symbol"] == SENSEX_DEC_FUT]
    assert all(q["include_oi"] == "1" and "include_greeks" not in q for q in futures)
    listed = [(q["symbol"], q["expiry_date"]) for q in fake.asked(CONTRACTS)]
    assert sorted(set(listed)) == [
        (SENSEX, "2026-12-10"),
        (SENSEX, "2026-12-17"),
        (NIFTY, "2026-12-08"),
        (NIFTY, "2026-12-15"),
    ]
    assert len(listed) == 4
    spans = [(q["range_from"], q["range_to"]) for q in fake.asked(EXPIRY_DATES)]
    assert spans == [("2026-08-30", "2026-12-17"), ("2026-08-30", "2026-12-17")]


def test_a_second_run_asks_nothing_kept_and_only_the_edge_again(tmp_path):
    run = ready(tmp_path)
    assert seconds(run, world()) == 0
    again = world()

    assert seconds(run, again) == 0

    asked = [(path, q["symbol"], q.get("range_from")) for path, q in again.calls]
    edge = str(day_start(date(2026, 12, 7)))
    assert asked == [(HISTORY, NIFTY, edge), (HISTORY, SENSEX, edge)]
    assert "Done: 0 fetched" in run.text
    state = run.out / "_state"
    assert (state / "5SEC" / "checkpoints.jsonl").is_file()
    assert not (state / "checkpoints.jsonl").exists()
    assert any((run.out / "_raw" / "5SEC" / "history-oi").rglob("*.json"))


def test_today_is_never_asked(tmp_path):
    run = ready(tmp_path)
    fake = world()

    assert seconds(run, fake) == 0

    candles = fake.asked(HISTORY) + fake.asked(EXPIRED)
    assert candles
    assert all(int(q["range_to"]) < day_start(TODAY) for q in candles)
    assert all(q["range_to"] == "2026-12-17" for q in fake.asked(EXPIRY_DATES))


def test_greeks_refused_at_five_seconds_are_asked_once_and_the_rest_plain(tmp_path):
    run = ready(tmp_path)
    fake = world()
    fake.refuse_greeks = True

    assert seconds(run, fake) == 0

    with_greeks = [q for q in fake.asked(EXPIRED) if q.get("include_greeks") == "1"]
    assert len(with_greeks) == 1
    for symbol in NIFTY_DEC_15 + SENSEX_DEC_17:
        assert history_days(fake, symbol)
    errors = read_lines(run.out / "_state" / "5SEC" / "errors.jsonl")
    assert [e["key"].split("/")[1] for e in errors if e["code"] == -50] == [
        "history",
        "history",
        "expired-greeks",
    ]
    assert "Greeks at 5 seconds refused" in run.text
    assert any((run.out / "_raw" / "5SEC" / "expired").rglob("*.json"))


def test_the_walk_ends_after_a_week_without_candles_when_nothing_is_refused(
    tmp_path,
):
    run = ready(tmp_path)
    fake = world()
    fake.edge = date(2026, 1, 1)

    assert seconds(run, fake) == 0

    assert walked(fake, NIFTY) == back_from(date(2026, 12, 17), 18)
    edges = read_lines(run.out / "_state" / "5SEC" / "edges.jsonl")
    nifty = next(e for e in edges if e["spot"] == NIFTY)
    assert (nifty["how"], nifty["day"], nifty["oldest"]) == (
        "no candles",
        "2026-11-30",
        "2026-12-07",
    )
