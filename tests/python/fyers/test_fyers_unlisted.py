from datetime import date, datetime

import pytest
from fyers_chains import SENSEX, VIX, Plain, keep_index, read_chain_day
from fyers_moved import keep_list, pin
from fyers_short import CONTRACTS, candles_asked, files_of
from fyers_wide import TODAY, Wide
from fyers_world import at, minutes, weekdays
from test_fyers_cli import Run

from tools.fyers.ist import IST
from tools.fyers.names import monthly_code, weekly_code
from tools.fyers.rawstore import Raw

BEFORE, EXPIRY, AFTER = (date(2026, 9, 17), date(2026, 9, 24), date(2026, 10, 1))
EARLIER, FAR, MOVED = date(2026, 9, 10), date(2026, 10, 8), date(2026, 9, 29)
DAYS = weekdays(date(2026, 9, 21), EXPIRY)
DATES = "/data/history/fno/expired/expiry-dates"
MONTH = monthly_code(EXPIRY)
NIGHT = datetime(2026, 12, 30, 21, 0, tzinfo=IST)
ONE = ("unlisted", "--underlying", "SENSEX", "--expiry", f"{EXPIRY}")
STRIKES = {BEFORE: range(79_000, 80_300, 100), AFTER: range(79_500, 80_600, 100)}
SHORT = (75_000, 80_000)


def monthly(strike, side="CE"):
    return f"BSE:SENSEX{MONTH}{strike}{side}"


def pairs(strikes, code=MONTH):
    return [f"BSE:SENSEX{code}{k}{side}" for k in strikes for side in ("CE", "PE")]


EVERY = pairs(range(79_000, 80_600, 100))
FIRST = monthly(79_700, "PE")


def fyers(known=EVERY):
    wide = Wide()
    for symbol in known:
        wide.expired[(symbol, "1")] = minutes(DAYS)
    return wide


@pytest.fixture
def run(tmp_path):
    run = Run(tmp_path, now=NIGHT)
    run.token(issued=NIGHT)
    run.masters()
    pin(run.out, TODAY)
    raw = Raw(run.out, Plain())
    for day, strikes in STRIKES.items():
        keep_list(raw, SENSEX, day, pairs(strikes, weekly_code(day)))
    for day in (EARLIER, FAR):
        keep_list(raw, SENSEX, day, pairs(range(60_000, 61_000, 100), weekly_code(day)))
    keep_list(raw, SENSEX, EXPIRY, pairs(SHORT[1:]))
    return run


def ask(run, wide, *argv, code=0):
    run.send = wide.send
    run.lines.clear()
    assert run(*ONE, *argv) == code, run.text
    return wide


def test_each_strike_beside_it_is_asked_once_by_its_name_the_middle_one_first(run):
    wide = ask(run, fyers(), "--workers", "1")
    assert candles_asked(wide)[0] == FIRST
    assert sorted(set(candles_asked(wide))) == sorted(EVERY)
    greeks = {q["symbol"] for p, q in wide.calls if q.get("include_greeks") == "1"}
    assert greeks == set(EVERY)
    assert not {path for path, _ in wide.calls} & {CONTRACTS, DATES}
    place = f"{SENSEX} {EXPIRY}"
    beside = f"the strikes are those of {BEFORE} and {AFTER}"
    assert f"{place}: FYERS' list names 2 options; {beside}" in run.lines
    assert "32 names, 32 of them not asked yet" in run.lines
    assert "32 of 32 names hold candles" in run.lines
    assert "are listed under" not in run.text


def test_the_answers_are_kept_as_the_download_keeps_them_and_asked_once(run):
    before = files_of(run)
    ask(run, fyers())
    place = f"BSE_SENSEX-INDEX/{EXPIRY}"
    name = FIRST.replace(":", "_")
    assert (run.out / "_raw/1MIN/expired-greeks" / place / name).is_dir()
    assert (run.out / "_coverage/option" / place / f"{name}.json").is_file()
    after = files_of(run)
    raw = {name: data for name, data in before.items() if name.startswith("_raw/")}
    assert {name: after[name] for name in raw} == raw
    assert ask(run, fyers()).calls == []


def test_the_days_chain_takes_their_strikes(run):
    wide = fyers()
    for symbol in (SENSEX, VIX):
        wide.history[(symbol, "1")] = minutes(DAYS)
    ask(run, wide)
    raw = Raw(run.out, Plain())
    keep_index(raw, SENSEX, DAYS[1], {at(DAYS[1], 9, 15): 80_010.0})
    day = f"{DAYS[1]}"
    assert run("frames", "--stage", "1", "--from", day, "--to", day) == 0, run.text
    header, frames = read_chain_day(run.out, "BSE", "SENSEX", DAYS[1])
    assert header.expiry_date == f"{EXPIRY}"
    assert len(frames[0].strikes) == len(EVERY) // 2


@pytest.mark.parametrize("answer", ["no candle", "a refusal"])
def test_when_fyers_does_not_know_the_first_no_other_is_asked(run, answer):
    wide = fyers(pairs(SHORT[1:]))
    if answer == "a refusal":
        wide.refuse[FIRST] = {"s": "error", "code": -300, "message": "Invalid symbol"}
    ask(run, wide, code=1)
    assert set(candles_asked(wide)) == {FIRST}
    said = f"FYERS gives no candle for {FIRST}, the first asked: the other 31 are not"
    assert said in run.text


def test_a_run_that_was_cut_goes_on_without_a_first_one_again(run):
    unknown = monthly(79_700)
    known = [name for name in EVERY if name != unknown]
    ask(run, fyers(known), "--name", FIRST)
    wide = ask(run, fyers(known), "--workers", "1")
    assert candles_asked(wide)[0] == unknown
    assert set(candles_asked(wide)) == set(EVERY) - {FIRST}
    assert "32 names, 31 of them not asked yet" in run.lines
    assert "31 of 32 names hold candles" in run.text


def test_a_name_that_is_listed_and_held_does_not_stand_for_the_unlisted(run):
    listed = pairs(SHORT[1:])
    ask(run, fyers(listed), "--name", listed[0])
    assert set(candles_asked(ask(run, fyers(listed), code=1))) == {FIRST}


def test_only_the_given_names_are_asked(run):
    names = [monthly(90_000), monthly(90_100, "PE")]
    argv = [part for name in names for part in ("--name", name)]
    wide = ask(run, fyers(names), *argv)
    assert set(candles_asked(wide)) == set(names)
    assert "2 names, 2 of them not asked yet" in run.text


def test_one_refused_with_the_greeks_is_asked_and_counted_without_them(run):
    wide = fyers([FIRST])
    wide.refuse_greeks = {FIRST}
    ask(run, wide, "--name", FIRST, "--underlying", SENSEX)
    assert candles_asked(wide) == [FIRST, FIRST]
    assert "1 of 1 names hold candles" in run.lines


def test_the_dry_run_counts_and_calls_nothing(run):
    held = files_of(run)
    run.send = run.no_network
    assert run(*ONE, "--dry-run") == 0, run.text
    assert run.lines[-1] == (
        f"The first asked is {FIRST}. 32 requests or more, about 1 minute at 400 a "
        "minute. Nothing was called."
    )
    assert files_of(run) == held


def test_options_of_it_that_fyers_files_under_another_date_are_named(run):
    keep_list(Raw(run.out, Plain()), SENSEX, MOVED, pairs((70_000, 71_000)))
    assert run(*ONE, "--dry-run") == 0, run.text
    line = f"{SENSEX} {EXPIRY}: 4 options of it are listed under {MOVED}"
    assert line in run.lines
    assert f"those of {BEFORE} and {AFTER}" in run.text


@pytest.mark.parametrize(
    ("argv", "said"),
    [
        (("--name", "BSE:SENSEX26O0180000CE"), "is no option of SENSEX that expires"),
        (("--name", "NSE:NIFTY26SEP25000CE"), "is no option of SENSEX that expires"),
        (("--underlying", "NIFTY99"), "no F&O underlying is named NIFTY99"),
        (("--expiry", "2026-12-30"), "is not over"),
        (("--expiry", "2026-08-27"), "give them with --name"),
    ],
)
def test_what_it_cannot_ask_is_refused_and_nothing_is_called(run, argv, said):
    run.lines.clear()
    assert run(*ONE, *argv) == 1
    assert said in run.lines[-1]


def test_no_expiry_beside_it_leaves_the_names_to_be_given(tmp_path, run):
    folder = run.out / "_raw/lists/contracts/BSE_SENSEX-INDEX"
    for day in (EARLIER, BEFORE, AFTER, FAR):
        (folder / f"{day}.json").unlink()
    assert run(*ONE, "--dry-run") == 1
    assert "no list of an expiry beside it is kept" in run.lines[-1]
