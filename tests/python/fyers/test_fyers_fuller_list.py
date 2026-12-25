import json
from datetime import date

import pytest
from fyers_short import (
    OCT,
    SBIN,
    again,
    downloaded,
    fyers,
    keep_list,
    new_in,
    short,
    whole,
)
from fyers_wide import MASTERS, TODAY
from fyers_world import reply
from test_fyers_cli import Plain
from test_fyers_lists_again import ONE, REFUSAL, cut_at
from tools.fyers.estimate import list_windows, underlying_count
from tools.fyers.left_fno import left_lines
from tools.fyers.progress_index import Index
from tools.fyers.rawstore import Raw
from tools.fyers.topup import Span


def fewer(stock: str, day: date) -> dict:
    return {**short(stock, day), "options": short(stock, day)["options"][:1]}


@pytest.fixture(params=[(whole, 13), (fewer, 2)], ids=["fuller", "shorter"])
def held(request, tmp_path):
    second, count = request.param
    raw = Raw(tmp_path, Plain())
    for first, last in list_windows(date(2018, 10, 10), TODAY):
        days = [str(OCT)] if first <= OCT <= last else []
        body = {"s": "ok", "data": {"expiry_dates": {"options": days, "futures": []}}}
        key = f"lists/expiries/{SBIN}/{first}_{last}"
        raw.keep(key, json.dumps(body), "ok", len(days))
    keep_list(raw, SBIN, OCT, short(SBIN, OCT))
    keep_list(raw, SBIN, OCT, second(SBIN, OCT), "contracts-again")
    return raw, tmp_path, count


def test_the_plan_counts_the_fuller_of_the_two_lists(held):
    raw, _, count = held
    detail = underlying_count(MASTERS, raw, SBIN, TODAY).detail
    assert detail == f"{count} contracts listed"


def test_the_count_of_the_stocks_that_left_reads_the_fuller_list(held):
    raw, out, count = held
    span = Span(TODAY, TODAY, TODAY)
    futures = 1 if count == 13 else 0
    left = left_lines(raw, out / "_state", [SBIN], span)[1]
    assert f"{futures} futures and {count - futures} options left" in left


def test_the_progress_page_reads_the_fuller_list(held):
    _, out, count = held
    index = Index(out)
    index.refresh()
    place = (SBIN, str(OCT))
    assert index.contract_counts[place] == count
    read = index.distinct_contracts(*place, lambda path: path.read_bytes())
    assert read == count


def test_a_refused_second_list_is_not_one_the_next_download_asks(tmp_path):
    run = downloaded(tmp_path)

    def failing() -> str:
        run.lines.clear()
        assert run("status") == 0
        return next(x for x in run.text.splitlines() if x.startswith("Failing"))

    before = failing()
    run.send = cut_at(fyers(), SBIN, reply(REFUSAL, 400))
    assert run("lists-again", *ONE) == 0
    assert "contracts-again" in (run.out / "_state/errors.jsonl").read_text()
    assert failing() == before


def test_the_new_contracts_are_missed_until_their_day_files_are_written(tmp_path):
    run = downloaded(tmp_path)
    window = ("--from", "2026-01-01", "--to", "2026-12-02")
    listed = tmp_path / "unconverted.txt"

    def write_files() -> None:
        assert run("frames", "--stage", "1", "--stage", "4", *window) == 0
        assert run("fno", *window) == 0

    def missed() -> set[str]:
        run("unconverted", "--list", str(listed))
        return {line.split("\t")[1] for line in listed.read_text().splitlines()}

    write_files()
    before = missed()
    again(run, fyers(), *ONE)
    new = {key.split("/")[4] for key in missed() - before}
    assert new == set(new_in(SBIN))
    write_files()
    assert missed() == before
