import json

import pytest
from fyers_short import (
    CONTRACTS,
    OCT,
    SBIN,
    TCS,
    again,
    candles_asked,
    downloaded,
    files_of,
    fyers,
    lists_asked,
    names,
    new_in,
    short,
    whole,
)
from fyers_world import reply
from test_fyers_cli import Run
from tools.fyers.transport import NetworkError

BOTH = [(SBIN, str(OCT)), (TCS, str(OCT))]
ONE = ("--underlying", "SBIN")
FIRST = "_raw/lists/contracts/NSE_SBIN-EQ/2026-10-27.json"
SECOND = "_raw/lists/contracts-again/NSE_SBIN-EQ/2026-10-27.json"
EXPIRED_TOKEN = reply({"s": "error", "code": -8, "message": "expired"}, 401)
TOO_MANY = reply({"s": "error", "code": -429, "message": "rate limit"}, 429)
REFUSAL = {"s": "error", "code": -50, "message": "Invalid input"}


def contracts_in(run: Run, name: str) -> dict:
    return json.loads((run.out / name).read_text())["data"]["contracts"]


def test_each_short_list_is_asked_once_more_and_kept_beside_the_first(tmp_path):
    run = downloaded(tmp_path)
    before = files_of(run)
    wide = again(run, fyers())
    assert sorted(lists_asked(wide)) == BOTH
    assert contracts_in(run, SECOND) == whole(SBIN, OCT)
    line = f"{SBIN} {OCT}: now 13 contracts, a future among them, in place of 2"
    assert line in run.text
    after = files_of(run)
    raw = {name: data for name, data in before.items() if name.startswith("_raw/")}
    assert {name: after.get(name) for name in raw} == raw
    log = "_state/checkpoints.jsonl"
    assert after[log].startswith(before[log])


def test_the_contracts_the_fuller_list_adds_are_asked_and_none_already_held(tmp_path):
    run = downloaded(tmp_path)
    wide = again(run, fyers(), *ONE)
    assert sorted(candles_asked(wide)) == sorted(new_in(SBIN))
    greeks = {
        q["symbol"]
        for p, q in wide.calls
        if p != CONTRACTS and q.get("include_greeks") == "1"
    }
    assert greeks == set(new_in(SBIN)[1:])


def test_every_future_is_asked_before_any_option(tmp_path):
    wide = again(downloaded(tmp_path), fyers(), "--workers", "1")
    futures = [names(stock, OCT)[0] for stock in (SBIN, TCS)]
    assert candles_asked(wide)[:2] == futures


def test_the_answers_are_kept_and_covered_as_the_download_keeps_them(tmp_path):
    run = downloaded(tmp_path)
    again(run, fyers(), *ONE)
    future = names(SBIN, OCT)[0].replace(":", "_")
    place = "NSE_SBIN-EQ/2026-10-27"
    assert (run.out / "_raw/1MIN/expired" / place / future).is_dir()
    assert (run.out / "_coverage/future" / place / f"{future}.json").is_file()
    wide = fyers()
    run.send = wide.send
    assert run("download", "--stage", "4") == 0
    assert wide.calls == []


def test_a_second_run_asks_nothing(tmp_path):
    run = downloaded(tmp_path)
    again(run, fyers())
    assert again(run, fyers()).calls == []


def test_a_download_asks_for_the_contracts_of_the_fuller_list(tmp_path):
    run = downloaded(tmp_path)
    wide = fyers()
    wide.blocked = {symbol: EXPIRED_TOKEN for symbol in new_in(SBIN)}
    again(run, wide, *ONE, code=3)
    later = fyers()
    run.send = later.send
    assert run("download", "--stage", "4") == 0
    assert sorted(candles_asked(later)) == sorted(new_in(SBIN))


def cut_at(wide, stock: str, answer):
    def send(method, url, headers, body):
        got = wide.send(method, url, headers, body)
        path, query = wide.calls[-1]
        if path != CONTRACTS or query["symbol"] != stock:
            return got
        if isinstance(answer, NetworkError):
            raise answer
        return answer

    return send


@pytest.mark.parametrize(
    ("answer", "code", "said"),
    [
        (EXPIRED_TOKEN, 3, "log in"),
        (TOO_MANY, 4, "tomorrow"),
        (NetworkError("no route"), 5, "run the command again"),
    ],
    ids=["login", "guard", "network"],
)
def test_what_stops_a_download_stops_it_and_the_next_run_goes_on(
    tmp_path, answer, code, said
):
    run = downloaded(tmp_path)
    run.send = cut_at(fyers(), TCS, answer)
    assert run("lists-again", "--workers", "1") == code
    assert said in run.text
    (run.out / "_state/limits.json").unlink(missing_ok=True)
    wide = again(run, fyers())
    assert lists_asked(wide) == [(TCS, str(OCT))]
    future, options = names(TCS, OCT)
    assert set(candles_asked(wide)) == {*new_in(SBIN), future, *options}


def test_a_list_fyers_refuses_is_named_and_asked_on_the_next_run(tmp_path):
    run = downloaded(tmp_path)
    run.send = cut_at(fyers(), TCS, reply(REFUSAL, 400))
    assert run("lists-again") == 0
    assert f"{TCS} {OCT}: FYERS did not answer" in run.text
    assert "1 failed" in run.text
    assert lists_asked(again(run, fyers())) == [(TCS, str(OCT))]


def test_a_list_fyers_still_answers_short_is_named_and_not_asked_again(tmp_path):
    run = downloaded(tmp_path)
    wide = again(run, fyers(short))
    for stock in (SBIN, TCS):
        assert (
            f"{stock} {OCT}: still short: 2 contracts, no future, "
            "where 13 contracts are usual"
        ) in run.text
    assert not set(candles_asked(wide)) & {*new_in(SBIN), *new_in(TCS)}
    wide = again(run, fyers())
    assert lists_asked(wide) == []
    assert "still short" in run.text


def test_many_contracts_without_the_future_are_still_named(tmp_path):
    run = downloaded(tmp_path)

    def no_future(stock, day):
        return {**whole(stock, day), "futures": []}

    again(run, fyers(no_future), *ONE)
    assert f"{SBIN} {OCT}: still short: 12 contracts, no future" in run.text


def test_a_second_answer_with_fewer_contracts_leaves_the_first_in_use(tmp_path):
    run = downloaded(tmp_path)

    def fewer(stock, day):
        return {"options": names(stock, day)[1][5:6], "futures": []}

    wide = again(run, fyers(fewer), *ONE)
    assert candles_asked(wide) == []
    assert contracts_in(run, FIRST) == short(SBIN, OCT)
    assert "still short: 2 contracts" in run.text


def test_an_expiry_and_a_stock_narrow_it(tmp_path):
    run = downloaded(tmp_path)
    assert lists_asked(again(run, fyers(), "--expiry", "2026-11-23")) == []
    wide = again(run, fyers(), "--expiry", str(OCT), "--underlying", TCS)
    assert lists_asked(wide) == [(TCS, str(OCT))]
    assert lists_asked(again(run, fyers(), "--expiry", str(OCT))) == [(SBIN, str(OCT))]


@pytest.mark.parametrize(
    "narrowed", [("--underlying", "HDFCBANK"), ("--expiry", "2026-10-28")]
)
def test_a_name_or_an_expiry_with_no_kept_list_is_refused(tmp_path, narrowed):
    run = downloaded(tmp_path)
    again(run, fyers(), *narrowed, code=1)
    assert f"no contract list is kept for {narrowed[1]}" in run.text
