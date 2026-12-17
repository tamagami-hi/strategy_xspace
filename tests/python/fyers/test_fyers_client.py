import json
from datetime import date
from urllib.parse import parse_qs, urlsplit

from fyers_world import fixture, reply
from tools.fyers.client import FyersClient
from tools.fyers.credentials import Token
from tools.fyers.ist import day_end, day_start

TOKEN = Token("SPXXXXE7-100", "eyJ.access", None, None)


class Direct:
    def __init__(self):
        self.runs = 0

    def run(self, call):
        self.runs += 1
        return call()


def client_and_requests(body):
    requests = []

    def send(method, url, headers, payload):
        parts = urlsplit(url)
        query = {k: v[0] for k, v in parse_qs(parts.query).items()}
        requests.append(
            (
                method,
                f"{parts.scheme}://{parts.netloc}{parts.path}",
                headers,
                query,
                payload,
            )
        )
        return reply(body)

    limiter = Direct()
    return FyersClient(send, TOKEN, limiter), requests, limiter


def test_history_asks_for_one_minute_candles_over_whole_days_in_india():
    client, requests, _ = client_and_requests(fixture("history_curl_ok.json"))
    got = client.history(
        "NSE:NIFTY50-INDEX",
        "1",
        day_start(date(2026, 9, 1)),
        day_end(date(2026, 12, 9)),
        oi=False,
    )
    method, url, headers, query, payload = requests[0]
    assert (method, url, payload) == (
        "GET",
        "https://api-t1.fyers.in/data/history",
        None,
    )
    assert headers == {"Authorization": "SPXXXXE7-100:eyJ.access"}
    assert query == {
        "symbol": "NSE:NIFTY50-INDEX",
        "resolution": "1",
        "date_format": "0",
        "range_from": str(day_start(date(2026, 9, 1))),
        "range_to": str(day_end(date(2026, 12, 9))),
    }
    assert got.body["candles"][0][0] == 1621814400
    assert got.text == json.dumps(fixture("history_curl_ok.json"))


def test_a_coarser_step_asks_its_own_resolution():
    client, requests, _ = client_and_requests(fixture("history_curl_ok.json"))
    client.history("NSE:SBIN-EQ", "1D", 315513000, 1499020199, oi=False)
    assert requests[0][3]["resolution"] == "1D"


def test_day_bounds_are_midnight_to_the_last_second_in_india():
    assert day_start(date(2026, 9, 1)) == 1788201000
    assert day_end(date(2026, 9, 1)) == 1788287399


def test_history_of_a_future_asks_for_open_interest():
    client, requests, _ = client_and_requests(fixture("history_curl_ok.json"))
    client.history("NSE:NIFTY26DECFUT", "1", 1795545000, 1796063399, oi=True)
    assert requests[0][3]["oi_flag"] == "1"


def test_expired_history_asks_for_open_interest_and_no_greeks():
    client, requests, _ = client_and_requests(fixture("expired_ok.json"))
    client.expired_history(
        "NSE:NIFTY2690125000CE",
        "1",
        day_start(date(2026, 8, 25)),
        day_end(date(2026, 9, 1)),
    )
    _, url, headers, query, _ = requests[0]
    assert url == "https://api-t1.fyers.in/data/history/fno/expired/historical-data"
    assert headers == {"Authorization": "SPXXXXE7-100:eyJ.access"}
    assert query == {
        "symbol": "NSE:NIFTY2690125000CE",
        "resolution": "1",
        "date_format": "0",
        "range_from": str(day_start(date(2026, 8, 25))),
        "range_to": str(day_end(date(2026, 9, 1))),
        "include_oi": "1",
    }


def test_expiry_dates_ask_by_calendar_date():
    client, requests, _ = client_and_requests(fixture("expiry_dates_ok.json"))
    client.expiry_dates("NSE:NIFTY50-INDEX", date(2026, 8, 18), date(2027, 1, 4))
    _, url, _, query, _ = requests[0]
    assert url == "https://api-t1.fyers.in/data/history/fno/expired/expiry-dates"
    assert query == {
        "symbol": "NSE:NIFTY50-INDEX",
        "range_from": "2026-08-18",
        "range_to": "2027-01-04",
        "date_format": "1",
    }


def test_expired_contracts_ask_by_underlying_and_expiry():
    client, requests, _ = client_and_requests(fixture("underlying_symbols_ok.json"))
    client.contracts("BSE:SENSEX-INDEX", date(2026, 9, 4))
    _, url, _, query, _ = requests[0]
    assert url == "https://api-t1.fyers.in/data/history/fno/expired/underlying-symbols"
    assert query == {"symbol": "BSE:SENSEX-INDEX", "expiry_date": "2026-09-04"}


def test_every_call_goes_through_the_limiter():
    client, _, limiter = client_and_requests(fixture("underlying_symbols_ok.json"))
    client.contracts("BSE:SENSEX-INDEX", date(2026, 9, 4))
    client.expiry_dates("BSE:SENSEX-INDEX", date(2026, 9, 1), date(2026, 9, 30))
    assert limiter.runs == 2


def retrying(replies):
    from tools.fyers.transport import NetworkError

    slept = []
    script = iter(replies)

    def send(method, url, headers, payload):
        item = next(script)
        if isinstance(item, NetworkError):
            raise item
        return item

    return FyersClient(send, TOKEN, Direct(), sleep=slept.append), slept


def test_a_server_error_is_asked_again_after_a_pause_and_then_answers():
    from tools.fyers.transport import Reply

    good = reply(fixture("underlying_symbols_ok.json"))
    client, slept = retrying([Reply(503, "busy"), Reply(502, "{}"), good])
    assert client.contracts("NSE:SBIN-EQ", date(2025, 3, 27)).body["s"] == "ok"
    assert len(slept) == 2 and all(pause > 0 for pause in slept)


def test_a_server_error_that_lasts_is_an_api_error_after_the_retries():
    import pytest
    from tools.fyers.answers import ApiError
    from tools.fyers.client import RETRIES
    from tools.fyers.transport import Reply

    client, slept = retrying([Reply(500, "down")] * (RETRIES + 1))
    with pytest.raises(ApiError):
        client.contracts("NSE:SBIN-EQ", date(2025, 3, 27))
    assert len(slept) == RETRIES


def test_a_network_error_is_retried_inside_the_run():
    from tools.fyers.transport import NetworkError

    good = reply(fixture("underlying_symbols_ok.json"))
    client, slept = retrying([NetworkError("reset"), NetworkError("timeout"), good])
    assert client.contracts("NSE:SBIN-EQ", date(2025, 3, 27)).body["s"] == "ok"
    assert len(slept) == 2


def test_a_lasting_network_error_ends_the_run_after_the_retries():
    import pytest
    from tools.fyers.client import RETRIES
    from tools.fyers.transport import NetworkError

    client, slept = retrying([NetworkError("down")] * (RETRIES + 1))
    with pytest.raises(NetworkError):
        client.contracts("NSE:SBIN-EQ", date(2025, 3, 27))
    assert len(slept) == RETRIES


def test_a_symbol_with_an_ampersand_is_sent_whole_when_greeks_are_asked():
    urls = []

    def send(method, url, headers, payload):
        urls.append(url)
        return reply(fixture("expired_ok.json"))

    client = FyersClient(send, TOKEN, Direct())
    client.expired_history("NSE:M&M26DEC3000CE", "1", 1, 2, greeks=True)
    query = urlsplit(urls[0]).query
    assert "symbol=NSE%3AM%26M26DEC3000CE&" in query
    assert parse_qs(query)["symbol"] == ["NSE:M&M26DEC3000CE"]
    assert parse_qs(query)["include_greeks"] == ["1"]
