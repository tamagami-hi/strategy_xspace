import json
from datetime import date

import pytest
from fyers_world import fixture, reply
from tools.fyers.answers import (
    ApiError,
    RateLimited,
    Refusal,
    ServerError,
    TokenRejected,
    answer,
    candle_closes,
    candle_times,
    contract_lists,
    expiry_lists,
)
from tools.fyers.transport import Reply


def test_the_history_answer_gives_each_candles_start_and_close():
    body = answer(reply(fixture("history_curl_ok.json")))
    assert candle_times(body) == [1621814400, 1621900800, 1621987200, 1622073600]
    assert candle_closes(body)[0] == (1621814400, 412.05)


def test_the_history_answer_with_code_and_message_reads_the_same_way():
    body = answer(reply(fixture("history_sdk_ok.json")))
    assert candle_closes(body) == [(1690934400, 598.45), (1691020800, 590.5)]


def test_the_expired_answer_is_read_by_its_column_names():
    body = answer(reply(fixture("expired_ok.json")))
    assert candle_times(body) == [1742960700, 1742964300, 1742967900, 1742971500]
    assert candle_closes(body)[-1] == (1742971500, 606.50)


def test_columns_in_another_order_are_read_by_name():
    body = {
        "s": "ok",
        "columns": ["close", "timestamp", "open", "high", "low", "volume"],
        "candles": [[101.5, 1742960700, 100, 102, 99, 10]],
    }
    assert candle_closes(answer(reply(body))) == [(1742960700, 101.5)]


def test_no_data_is_an_empty_answer_not_a_failure():
    body = answer(reply(fixture("expired_no_data.json")))
    assert body["s"] == "no_data"
    assert candle_times(body) == []


def test_null_greeks_leave_the_candle_readable():
    body = {"s": "ok", **fixture("expired_null_greeks_fragment.json")}
    assert candle_closes(answer(reply(body))) == [(1681357500, 1080.50)]


def test_a_null_close_is_left_out_of_the_closes_but_its_minute_is_kept():
    body = {
        "s": "ok",
        "candles": [
            [1681357500, None, None, None, None, None],
            [1681357560, 1, 1, 1, 2, 0],
        ],
    }
    assert candle_times(body) == [1681357500, 1681357560]
    assert candle_closes(body) == [(1681357560, 2)]


def test_invalid_input_is_an_api_error_with_fyers_code_and_message():
    with pytest.raises(ApiError) as refused:
        answer(reply(fixture("expired_invalid_input.json"), 422))
    assert refused.value.code == -50
    assert refused.value.message == "Invalid input"


@pytest.mark.parametrize("code", [-8, -15, -16, -17])
def test_each_token_error_code_asks_for_a_new_login(code):
    with pytest.raises(TokenRejected, match="log in again"):
        answer(reply({"s": "error", "code": code, "message": "token"}, 400))


def test_an_unauthorised_status_without_json_asks_for_a_new_login():
    with pytest.raises(TokenRejected):
        answer(Reply(401, "<html>Unauthorized</html>"))


@pytest.mark.parametrize(
    ("status", "body"),
    [
        (429, {"s": "error", "code": -429, "message": "rate limit"}),
        (400, {"s": "error", "code": -360, "message": "standard plan limit"}),
        (200, {"s": "error", "code": -429, "message": "rate limit"}),
    ],
)
def test_rate_limit_answers_are_told_apart(status, body):
    with pytest.raises(RateLimited):
        answer(reply(body, status))


def test_a_429_status_without_json_is_a_rate_limit():
    with pytest.raises(RateLimited):
        answer(Reply(429, "Too Many Requests"))


CLOUDFLARE = "<!DOCTYPE html><html><body>Error code 1010</body></html>"
SUPPORT = "Something went wrong. Please contact support"


@pytest.mark.parametrize(
    ("status", "text"),
    [
        (403, CLOUDFLARE),
        (403, json.dumps({"success": False, "errors": [{"code": 1010}]})),
        (408, json.dumps({"s": "error", "code": -1, "message": "timeout"})),
        (400, json.dumps({"s": "error", "code": -99, "message": SUPPORT})),
        (200, json.dumps({"s": "error", "code": -99, "message": SUPPORT})),
        (400, "Bad Request"),
        (200, "<html></html>"),
    ],
)
def test_an_answer_that_is_no_fyers_refusal_is_a_server_error_asked_again(status, text):
    with pytest.raises(ServerError):
        answer(Reply(status, text))


@pytest.mark.parametrize("status", [200, 400, 403, 422])
def test_a_fyers_json_error_is_a_refusal(status):
    with pytest.raises(Refusal) as refused:
        answer(reply({"s": "error", "code": -50, "message": "Invalid input"}, status))
    assert refused.value.code == -50


def test_a_malformed_candle_refuses_the_whole_answer():
    body = {"s": "ok", "candles": [[1742960700, 1, 2, 0, 1, 5], ["late", 1, 2]]}
    with pytest.raises(ApiError, match="malformed candle"):
        candle_times(answer(reply(body)))


def test_the_expiry_dates_answer_gives_options_and_futures_dates():
    options, futures = expiry_lists(answer(reply(fixture("expiry_dates_ok.json"))))
    assert options == [date(2025, 1, 30), date(2025, 2, 27), date(2025, 3, 27)]
    assert futures == options


def test_the_expired_contracts_answer_gives_the_symbols():
    options, futures = contract_lists(
        answer(reply(fixture("underlying_symbols_ok.json")))
    )
    assert futures == ["NSE:SBIN25MARFUT"]
    assert options == [
        "NSE:SBIN25MAR320PE",
        "NSE:SBIN25MAR320CE",
        "NSE:SBIN25MAR340PE",
        "NSE:SBIN25MAR340CE",
    ]


def test_an_expiry_answer_with_a_bad_date_is_refused():
    body = {
        "s": "ok",
        "data": {"expiry_dates": {"options": ["27-03-2025"], "futures": []}},
    }
    with pytest.raises(ApiError, match="expiry"):
        expiry_lists(body)
