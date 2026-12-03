import json
import stat
from datetime import datetime

import pytest
from tools.fyers.credentials import (
    REDIRECT_URI,
    CredentialError,
    Credentials,
    LoginNeeded,
    Token,
    app_id_hash,
    load_credentials,
    load_token,
    save_token,
)
from tools.fyers.ist import IST, token_expiry

APP_ID = "SPXXXXE7-100"
SECRET = "K1T2S3"


def credentials_file(folder, **fields):
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / "fyers.json"
    path.write_text(json.dumps(fields))
    return path


def a_token(issued: datetime) -> Token:
    return Token(APP_ID, "eyJ0eXAiOi.token", issued, token_expiry(issued))


def test_app_id_hash_is_sha256_of_app_id_colon_secret():
    credentials = Credentials(APP_ID, SECRET, REDIRECT_URI)
    expected = "9418f90b658727e76ab34aefb3eb179a35617d43cab35ddbf0a86c760c5e5532"
    assert app_id_hash(credentials) == expected


def test_credentials_are_read_with_the_plans_redirect_when_none_is_given(tmp_path):
    path = credentials_file(tmp_path / "home", app_id=APP_ID, app_secret=SECRET)
    credentials = load_credentials(path, repository=tmp_path / "checkout")
    assert credentials.app_id == APP_ID
    assert credentials.app_secret == SECRET
    assert credentials.redirect_uri == REDIRECT_URI


def test_credentials_take_the_redirect_the_app_was_made_with(tmp_path):
    own = "https://example.org/fyers"
    path = credentials_file(
        tmp_path / "home", app_id=APP_ID, app_secret=SECRET, redirect_uri=own
    )
    assert load_credentials(path, repository=tmp_path / "x").redirect_uri == own


def test_credentials_inside_the_repository_are_refused(tmp_path):
    checkout = tmp_path / "checkout"
    path = credentials_file(checkout / "tools", app_id=APP_ID, app_secret=SECRET)
    with pytest.raises(CredentialError, match="outside the repository"):
        load_credentials(path, repository=checkout)


@pytest.mark.parametrize(
    "fields",
    [{"app_id": APP_ID}, {"app_secret": SECRET}, {"app_id": "", "app_secret": SECRET}],
)
def test_credentials_need_both_the_app_id_and_the_secret(tmp_path, fields):
    path = credentials_file(tmp_path / "home", **fields)
    with pytest.raises(CredentialError, match="app_id and app_secret"):
        load_credentials(path, repository=tmp_path / "checkout")


def test_a_credentials_file_that_is_not_json_is_refused_without_its_text(tmp_path):
    path = tmp_path / "fyers.json"
    path.write_text(f"app_id={APP_ID} secret={SECRET}")
    with pytest.raises(CredentialError) as refused:
        load_credentials(path, repository=tmp_path / "checkout")
    assert SECRET not in str(refused.value)
    assert APP_ID not in str(refused.value)


def test_credentials_and_tokens_never_show_their_values():
    credentials = Credentials(APP_ID, SECRET, REDIRECT_URI)
    token = a_token(datetime(2026, 12, 3, 9, 0, tzinfo=IST))
    shown = repr(credentials) + str(credentials) + repr(token) + str(token)
    assert SECRET not in shown
    assert APP_ID not in shown
    assert token.access_token not in shown


def test_the_token_file_is_private_and_holds_no_secret(tmp_path):
    issued = datetime(2026, 12, 3, 9, 0, tzinfo=IST)
    path = save_token(
        tmp_path / "home" / "token.json", a_token(issued), repository=tmp_path / "x"
    )
    assert stat.S_IMODE(path.stat().st_mode) == 0o600
    text = path.read_text()
    assert SECRET not in text
    assert "eyJ0eXAiOi.token" in text


def test_a_token_inside_the_repository_is_refused(tmp_path):
    checkout = tmp_path / "checkout"
    issued = datetime(2026, 12, 3, 9, 0, tzinfo=IST)
    with pytest.raises(CredentialError, match="outside the repository"):
        save_token(checkout / "token.json", a_token(issued), repository=checkout)


def test_a_saved_token_reads_back_until_it_expires(tmp_path):
    issued = datetime(2026, 12, 3, 9, 0, tzinfo=IST)
    path = save_token(tmp_path / "t.json", a_token(issued), repository=tmp_path / "x")
    before = datetime(2026, 12, 4, 6, 29, tzinfo=IST)
    token = load_token(path, before, repository=tmp_path / "x")
    assert token.header() == f"{APP_ID}:eyJ0eXAiOi.token"
    assert token.expires_at == datetime(2026, 12, 4, 6, 30, tzinfo=IST)


def test_an_expired_token_asks_for_a_new_login(tmp_path):
    issued = datetime(2026, 12, 3, 9, 0, tzinfo=IST)
    path = save_token(tmp_path / "t.json", a_token(issued), repository=tmp_path / "x")
    after = datetime(2026, 12, 4, 6, 30, tzinfo=IST)
    with pytest.raises(LoginNeeded, match="log in again"):
        load_token(path, after, repository=tmp_path / "x")


def test_no_token_asks_for_a_login(tmp_path):
    now = datetime(2026, 12, 3, 9, 0, tzinfo=IST)
    with pytest.raises(LoginNeeded, match="log in"):
        load_token(tmp_path / "none.json", now, repository=tmp_path / "x")


@pytest.mark.parametrize(
    ("issued", "expires"),
    [
        (
            datetime(2026, 12, 3, 9, 0, tzinfo=IST),
            datetime(2026, 12, 4, 6, 30, tzinfo=IST),
        ),
        (
            datetime(2026, 12, 3, 5, 0, tzinfo=IST),
            datetime(2026, 12, 3, 6, 30, tzinfo=IST),
        ),
        (
            datetime(2026, 12, 3, 6, 30, tzinfo=IST),
            datetime(2026, 12, 4, 6, 30, tzinfo=IST),
        ),
    ],
)
def test_a_token_expires_at_the_next_0630_in_india(issued, expires):
    assert token_expiry(issued) == expires
