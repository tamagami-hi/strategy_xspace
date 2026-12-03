import secrets
import time
from collections.abc import Callable
from datetime import datetime
from html import escape
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

from tools.fyers.credentials import (
    CredentialError,
    Credentials,
    Token,
    outside,
    save_token,
)
from tools.fyers.login import (
    LoginError,
    auth_code_from_redirect,
    authorize_url,
    exchange,
    new_state,
)
from tools.fyers.transport import Reply

LOOPBACK = "127.0.0.1"
LOCAL_HOSTS = frozenset({"localhost", LOOPBACK})
LISTEN_SECONDS = 300
POLL_SECONDS = 0.5
RECEIVED = "Login received: the token is saved on the server. You can close this tab."
REFUSED = (
    "Refused: the state in this address is not this login's, so nothing was saved."
)


def check_redirect(credentials: Credentials, port: int) -> None:
    parts = urlsplit(credentials.redirect_uri)
    if (
        parts.scheme != "http"
        or parts.hostname not in LOCAL_HOSTS
        or parts.port != port
    ):
        raise LoginError(
            f"login --listen {port} needs the credentials' redirect_uri to be "
            f"http://localhost:{port}/..., exactly as the app is registered with FYERS"
        )


def state_of(path: str) -> str | None:
    values = parse_qs(urlsplit(path).query).get("state", [])
    return values[0] if len(values) == 1 else None


class Login:
    def __init__(
        self,
        credentials: Credentials,
        token_path: Path,
        repository: Path,
        now: Callable[[], datetime],
        send: Callable[[str, str, dict, bytes | None], Reply],
    ) -> None:
        self.credentials = credentials
        self.token_path = token_path
        self.repository = repository
        self.now = now
        self.send = send
        self.state = new_state()
        self.token: Token | None = None
        self.failure: LoginError | None = None

    def answer(self, path: str) -> tuple[int, str]:
        if not parse_qs(urlsplit(path).query):
            return 404, "Nothing here."
        returned = state_of(path)
        if returned is None or not secrets.compare_digest(returned, self.state):
            return 400, REFUSED
        try:
            code = auth_code_from_redirect(f"http://localhost{path}", self.state)
            token = exchange(self.send, self.credentials, code, self.now())
            save_token(self.token_path, token, self.repository)
        except (LoginError, CredentialError, OSError) as error:
            self.failure = LoginError(str(error))
            return 400, f"The login failed: {error}"
        self.token = token
        return 200, RECEIVED

    @property
    def ended(self) -> bool:
        return self.token is not None or self.failure is not None


def handler_for(login: Login) -> type[BaseHTTPRequestHandler]:
    class Redirect(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            status, text = login.answer(self.path)
            body = f"<!doctype html><title>FYERS login</title><p>{escape(text)}</p>".encode()
            self.send_response(status)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_: object) -> None:
            pass

    return Redirect


def bind(port: int, login: Login) -> HTTPServer:
    try:
        return HTTPServer((LOOPBACK, port), handler_for(login))
    except OSError:
        raise LoginError(f"port {port} is taken on this machine") from None


def listen(
    credentials: Credentials,
    token_path: Path,
    port: int,
    *,
    now: Callable[[], datetime],
    send: Callable[[str, str, dict, bytes | None], Reply],
    write: Callable[[str], None],
    repository: Path,
    seconds: float = LISTEN_SECONDS,
) -> tuple[Path, Token]:
    check_redirect(credentials, port)
    target = outside(token_path, repository)
    login = Login(credentials, target, repository, now, send)
    deadline = time.monotonic() + seconds
    with bind(port, login) as server:
        write(f"Listening on {LOOPBACK}:{port} for {seconds:g} seconds.")
        write("Open this address in the browser and log in on FYERS' own page:")
        write(authorize_url(credentials, login.state))
        while not login.ended:
            left = deadline - time.monotonic()
            if left <= 0:
                raise LoginError(
                    f"no login within {seconds:g} seconds; run the login again"
                )
            server.timeout = min(left, POLL_SECONDS)
            server.handle_request()
    if login.failure is not None:
        raise login.failure
    return target, login.token
