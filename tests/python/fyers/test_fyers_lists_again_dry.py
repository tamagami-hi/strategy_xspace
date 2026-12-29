import re
from datetime import date, datetime

import pytest
from fyers_short import (
    MONTHS,
    OCT,
    SBIN,
    TCS,
    again,
    candles_asked,
    downloaded,
    files_of,
    fyers,
    keep_list,
    lists_asked,
    names,
    new_in,
    short,
    whole,
)
from fyers_world import FIXTURES
from test_fyers_cli import Plain, Run
from test_fyers_lists_again import EXPIRED_TOKEN, ONE
from tools.fyers.ist import IST
from tools.fyers.rawstore import Raw

DEC = date(2026, 12, 29)
HELD_LIVE = "NSE:SBIN26DEC800CE"
DAY_AFTER = datetime(2026, 12, 30, 22, 0, tzinfo=IST)


def dry(run: Run, *argv) -> str:
    run.send = Run.no_network
    run.lines.clear()
    assert run("lists-again", "--dry-run", *argv) == 0, run.text
    return run.text


def counted(text: str) -> int:
    found = re.search(r"About (\d+) requests", text)
    assert found, text
    return int(found[1])


def test_a_dry_run_counts_the_lists_and_the_contracts_and_changes_nothing(tmp_path):
    run = downloaded(tmp_path)
    (run.home / "token.json").unlink()
    before = files_of(run)
    text = dry(run, "--per-minute", "3")
    assert files_of(run) == before
    for stock in (SBIN, TCS):
        assert (
            f"{stock} {OCT}: 2 contracts, no future, where 13 contracts are usual"
        ) in text
    assert "Short contract lists: 2, 2 of them not asked again yet" in text
    assert "about 22 contracts, estimated from the lists beside them" in text
    assert "About 24 requests, 8 minutes at 3 a minute. Nothing was called." in text


def test_the_dry_run_counts_what_the_run_asks(tmp_path):
    run = downloaded(tmp_path)
    count = counted(dry(run, *ONE))
    assert count == len(again(run, fyers(), *ONE).calls)
    assert counted(dry(run, *ONE)) == 0


def test_once_the_lists_are_asked_the_contracts_left_are_counted_exactly(tmp_path):
    run = downloaded(tmp_path)
    wide = fyers()
    wide.blocked = {symbol: EXPIRED_TOKEN for symbol in new_in(SBIN)[5:]}
    again(run, wide, *ONE, "--workers", "1", code=3)
    text = dry(run, *ONE)
    assert "Short contract lists: 1, 0 of them not asked again yet" in text
    assert "6 contracts of the lists asked again" in text
    assert counted(text) == 6


@pytest.mark.parametrize("pace", ["0", "401"])
def test_a_pace_the_run_would_refuse_is_refused_by_the_dry_run(tmp_path, pace):
    run = downloaded(tmp_path)
    run.lines.clear()
    assert run("lists-again", "--dry-run", "--per-minute", pace) == 1
    assert "--per-minute must be from 1 to 400" in run.text


def test_a_dry_run_before_any_download_says_so(tmp_path):
    run = Run(tmp_path)
    assert run("lists-again", "--dry-run") == 1
    assert "run python -m tools.fyers download first" in run.text


def test_after_the_run_date_the_list_is_asked_and_the_top_up_asks_its_contracts(
    tmp_path,
):
    run = downloaded(tmp_path)
    raw = Raw(run.out, Plain())
    keep_list(raw, SBIN, DEC, short(SBIN, DEC))
    run.now = DAY_AFTER
    run.token(issued=DAY_AFTER)
    for path in sorted(FIXTURES.glob("master_*.csv")):
        name = path.stem.removeprefix("master_")
        raw.keep_file(f"masters/{DAY_AFTER.date()}/{name}", ".csv", path.read_bytes())

    def later():
        wide = fyers()
        wide.expiries[SBIN]["futures"].append(str(DEC))
        wide.contracts[(SBIN, str(DEC))] = whole(SBIN, DEC)
        return wide

    text = dry(run, "--expiry", str(DEC))
    assert counted(text) == 1
    assert "Expiring since the run date, their contracts left to topup: 1" in text
    wide = again(run, later(), "--expiry", str(DEC))
    assert lists_asked(wide) == [(SBIN, str(DEC))]
    assert candles_asked(wide) == []
    wide = later()
    run.send = wide.send
    assert run("topup", "--stage", "4") == 0, run.text
    future, options = names(SBIN, DEC)
    assert set(candles_asked(wide)) == {future, *options, HELD_LIVE}
    assert str(DEC) not in {d for _, d in lists_asked(wide)}


def test_a_list_short_among_whole_months_is_the_only_one_found(tmp_path):
    text = dry(downloaded(tmp_path))
    for day in MONTHS:
        assert (f"{SBIN} {day}:" in text) == (day == OCT)
