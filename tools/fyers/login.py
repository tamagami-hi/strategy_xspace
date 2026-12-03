import json
import secrets
from collections.abc import Callable
from datetime import datetime
from urllib.parse import parse_qs, urlencode, urlsplit

from tools.fyers.answers import parsed
from tools.fyers.credentials import Credentials, Token, app_id_hash
from tools.fyers.ist import IST, token_expiry
from tools.fyers.transport import Reply

AUTH_HOST = "https://api-t1.fyers.in"
GENERATE = "/api/v3/generate-authcode"
VALIDATE = "/api/v3/validate-authcode"
STATE_BYTES = 32


class LoginError(Exception):
    pass


def new_state() -> str:
    return secrets.token_urlsafe(STATE_BYTES)


def authorize_url(credentials: Credentials, state: str) -> str:
    query = urlencode(
        {
            "client_id": credentials.app_id,
            "redirect_uri": credentials.redirect_uri,
            "response_type": "code",
            "state": state,
        }
    )
    return f"{AUTH_HOST}{GENERATE}?{query}"


def auth_code_from_redirect(pasted: str, state: str) -> str:
    query = parse_qs(urlsplit(pasted.strip()).query)

    def one(name: str) -> str | None:
        values = query.get(name, [])
        return values[0] if len(values) == 1 else None

    if not query:
        raise LoginError(
            "that is not the redirect; paste the whole address FYERS sent you to"
        )
    returned = one("state")
    if returned is None or not secrets.compare_digest(returned, state):
        raise LoginError(
            "the state in the address does not match this login; start the login again"
        )
    if one("s") not in (None, "ok"):
        raise LoginError(
            f"FYERS refused the login: code {one('code')}, {one('message')}"
        )
    code = one("auth_code")
    if not code:
        raise LoginError(
            "the address has no auth_code; paste the whole address FYERS sent you to"
        )
    return code


def exchange(
    send: Callable[[str, str, dict, bytes | None], Reply],
    credentials: Credentials,
    code: str,
    now: datetime,
) -> Token:
    body = {
        "grant_type": "authorization_code",
        "appIdHash": app_id_hash(credentials),
        "code": code,
    }
    reply = send(
        "POST",
        f"{AUTH_HOST}{VALIDATE}",
        {"Content-Type": "application/json"},
        json.dumps(body).encode(),
    )
    answer = parsed(reply.text) or {}
    if answer.get("s") != "ok":
        raise LoginError(
            f"FYERS refused the auth code: code {answer.get('code', reply.status)}, {answer.get('message', '')}"
        )
    access = answer.get("access_token")
    if not isinstance(access, str) or not access:
        raise LoginError("FYERS answered ok but sent no access_token")
    issued = now.astimezone(IST)
    return Token(credentials.app_id, access, issued, token_expiry(issued))
