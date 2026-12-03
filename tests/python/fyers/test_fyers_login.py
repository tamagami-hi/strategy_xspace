import json
from datetime import datetime
from urllib.parse import parse_qs, urlencode, urlsplit

import pytest
from fyers_world import fixture, reply
from tools.fyers.credentials import REDIRECT_URI, Credentials
from tools.fyers.ist import IST
from tools.fyers.login import (
    LoginError,
    auth_code_from_redirect,
    authorize_url,
    exchange,
    new_state,
)

CREDENTIALS = Credentials("SPXXXXE7-100", "K1T2S3", REDIRECT_URI)
NOW = datetime(2026, 12, 3, 9, 5, tzinfo=IST)


def redirect(**fields) -> str:
    return f"{REDIRECT_URI}?{urlencode(fields)}"


def test_the_login_address_carries_the_documented_parameters():
    parts = urlsplit(authorize_url(CREDENTIALS, "st4te"))
    query = parse_qs(parts.query)
    assert (parts.scheme, parts.netloc, parts.path) == (
        "https",
        "api-t1.fyers.in",
        "/api/v3/generate-authcode",
    )
    assert query == {
        "client_id": ["SPXXXXE7-100"],
        "redirect_uri": [REDIRECT_URI],
        "response_type": ["code"],
        "state": ["st4te"],
    }


def test_the_login_address_never_carries_the_secret():
    assert "K1T2S3" not in authorize_url(CREDENTIALS, new_state())


def test_each_login_gets_a_new_random_state():
    states = {new_state() for _ in range(20)}
    assert len(states) == 20
    assert all(len(state) >= 32 for state in states)


def test_the_auth_code_is_taken_from_the_redirect_when_its_state_matches():
    pasted = redirect(s="ok", code="200", auth_code="eyJ.auth", state="st4te")
    assert auth_code_from_redirect(f"  {pasted}\n", "st4te") == "eyJ.auth"


def test_a_redirect_with_another_state_is_refused():
    pasted = redirect(s="ok", code="200", auth_code="eyJ.auth", state="other")
    with pytest.raises(LoginError, match="state"):
        auth_code_from_redirect(pasted, "st4te")


def test_a_redirect_without_a_state_is_refused():
    with pytest.raises(LoginError, match="state"):
        auth_code_from_redirect(redirect(s="ok", auth_code="eyJ.auth"), "st4te")


def test_a_bare_auth_code_is_refused_because_its_state_cannot_be_checked():
    with pytest.raises(LoginError, match="whole address"):
        auth_code_from_redirect("eyJ.auth", "st4te")


def test_a_refused_login_says_what_fyers_said():
    pasted = redirect(s="error", code="-413", message="denied", state="st4te")
    with pytest.raises(LoginError, match="denied"):
        auth_code_from_redirect(pasted, "st4te")


def test_the_auth_code_is_exchanged_as_documented():
    sent = []

    def send(method, url, headers, body):
        sent.append((method, url, headers, json.loads(body)))
        return reply(fixture("validate_authcode_ok.json"))

    token = exchange(send, CREDENTIALS, "eyJ.auth", NOW)
    method, url, headers, body = sent[0]
    assert (method, url) == ("POST", "https://api-t1.fyers.in/api/v3/validate-authcode")
    assert headers == {"Content-Type": "application/json"}
    assert body == {
        "grant_type": "authorization_code",
        "appIdHash": "9418f90b658727e76ab34aefb3eb179a35617d43cab35ddbf0a86c760c5e5532",
        "code": "eyJ.auth",
    }
    assert token.access_token == "eyJ0eXAiOi***.eyJpc3MiOiJh***.HrSubihiFKXOpUOj_7***"
    assert token.app_id == "SPXXXXE7-100"
    assert token.expires_at == datetime(2026, 12, 4, 6, 30, tzinfo=IST)


def test_a_refused_exchange_names_fyers_code_and_message():
    def send(method, url, headers, body):
        return reply(
            {"s": "error", "code": -16, "message": "could not authenticate"}, 401
        )

    with pytest.raises(LoginError, match="-16.*could not authenticate"):
        exchange(send, CREDENTIALS, "eyJ.auth", NOW)


def test_an_exchange_without_an_access_token_is_refused():
    def send(method, url, headers, body):
        return reply({"s": "ok", "code": 200, "message": ""})

    with pytest.raises(LoginError, match="access_token"):
        exchange(send, CREDENTIALS, "eyJ.auth", NOW)
