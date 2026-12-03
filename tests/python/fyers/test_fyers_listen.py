import json
import socket
import threading
import urllib.error
import urllib.request
from datetime import datetime
from urllib.parse import parse_qs, urlencode, urlsplit

import pytest
from fyers_world import fixture, reply
from tools.fyers.credentials import CredentialError, Credentials
from tools.fyers.ist import IST
from tools.fyers.listen import listen
from tools.fyers.login import LoginError

NOW = datetime(2026, 12, 3, 21, 0, tzinfo=IST)
SECRET = "K1T2S3"


def free_port() -> int:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


class Login:
    def __init__(self, tmp_path, port=None, seconds=10.0, redirect=None, answer=None):
        self.port = port or free_port()
        uri = redirect or f"http://localhost:{self.port}/fyers"
        self.credentials = Credentials("SPXXXXE7-100", SECRET, uri)
        self.token_path = tmp_path / "home" / "token.json"
        self.lines = []
        self.ready = threading.Event()
        self.exchanged = []
        self.answer = answer or fixture("validate_authcode_ok.json")
        self.result = None
        self.error = None
        self.seconds = seconds
        self.checkout = tmp_path / "checkout"

    def write(self, line):
        self.lines.append(line)
        if "generate-authcode" in line:
            self.ready.set()

    def send(self, method, url, headers, body):
        self.exchanged.append(json.loads(body))
        return reply(self.answer)

    def run(self):
        try:
            self.result = listen(
                self.credentials,
                self.token_path,
                self.port,
                now=lambda: NOW,
                send=self.send,
                write=self.write,
                repository=self.checkout,
                seconds=self.seconds,
            )
        except (LoginError, CredentialError) as error:
            self.error = error

    def start(self):
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()
        assert self.ready.wait(5), self.lines
        return self

    def finish(self):
        self.thread.join(15)
        assert not self.thread.is_alive()
        return self

    @property
    def state(self):
        address = next(line for line in self.lines if "generate-authcode" in line)
        return parse_qs(urlsplit(address.strip()).query)["state"][0]

    def browse(self, path="/fyers", **query):
        url = f"http://127.0.0.1:{self.port}{path}"
        if query:
            url += "?" + urlencode(query)
        try:
            with urllib.request.urlopen(url, timeout=10) as answer:
                return answer.status, answer.read().decode()
        except urllib.error.HTTPError as error:
            return error.code, error.read().decode()


def test_a_redirect_with_the_right_state_saves_the_token_and_ends(tmp_path):
    login = Login(tmp_path).start()
    status, page = login.browse(
        s="ok", code="200", auth_code="eyJ.auth", state=login.state
    )
    login.finish()
    assert status == 200
    assert "Login received" in page
    assert login.error is None
    saved = json.loads(login.token_path.read_text())
    assert saved["access_token"].startswith("eyJ0eXAiOi")
    assert login.exchanged[0]["code"] == "eyJ.auth"
    path, token = login.result
    assert path == login.token_path
    assert token.expires_at == datetime(2026, 12, 4, 6, 30, tzinfo=IST)


def test_a_redirect_with_another_state_is_refused_and_saves_nothing(tmp_path):
    login = Login(tmp_path, seconds=2).start()
    status, page = login.browse(s="ok", auth_code="eyJ.auth", state="forged")
    login.finish()
    assert status == 400
    assert "state" in page
    assert login.exchanged == []
    assert not login.token_path.exists()
    assert "no login within" in str(login.error)


def test_a_redirect_without_a_state_is_refused_and_saves_nothing(tmp_path):
    login = Login(tmp_path, seconds=2).start()
    status, _ = login.browse(s="ok", auth_code="eyJ.auth")
    login.finish()
    assert status == 400
    assert login.exchanged == []
    assert not login.token_path.exists()


def test_a_refused_redirect_leaves_the_listener_waiting_for_the_real_one(tmp_path):
    login = Login(tmp_path).start()
    assert login.browse(s="ok", auth_code="stale", state="old-tab")[0] == 400
    assert login.browse("/favicon.ico")[0] == 404
    status, _ = login.browse(
        s="ok", code="200", auth_code="eyJ.auth", state=login.state
    )
    login.finish()
    assert status == 200
    assert [sent["code"] for sent in login.exchanged] == ["eyJ.auth"]
    assert login.token_path.exists()


def test_fyers_refusing_the_login_ends_it_without_a_token(tmp_path):
    login = Login(tmp_path).start()
    status, page = login.browse(
        s="error", code="-413", message="denied", state=login.state
    )
    login.finish()
    assert status == 400
    assert "denied" in page
    assert "denied" in str(login.error)
    assert not login.token_path.exists()


def test_a_refused_exchange_ends_the_login_without_a_token(tmp_path):
    answer = {"s": "error", "code": -16, "message": "could not authenticate"}
    login = Login(tmp_path, answer=answer).start()
    status, _ = login.browse(s="ok", auth_code="eyJ.auth", state=login.state)
    login.finish()
    assert status == 400
    assert "-16" in str(login.error)
    assert not login.token_path.exists()


def test_the_listener_gives_up_after_its_timeout(tmp_path):
    login = Login(tmp_path, seconds=0.5).start()
    login.finish()
    assert "no login within" in str(login.error)
    assert login.result is None
    assert not login.token_path.exists()


def outward_address():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
        try:
            probe.connect(("10.255.255.255", 1))
        except OSError:
            return None
        address = probe.getsockname()[0]
    return None if address.startswith("127.") else address


def test_the_listener_binds_the_loopback_only(tmp_path):
    login = Login(tmp_path, seconds=2).start()
    assert f"Listening on 127.0.0.1:{login.port}" in "\n".join(login.lines)
    outward = outward_address()
    if outward is not None:
        with (
            pytest.raises(OSError),
            socket.create_connection((outward, login.port), timeout=2),
        ):
            pass
    login.finish()


def test_a_port_taken_on_this_machine_is_refused_before_any_login(tmp_path):
    with socket.socket() as taken:
        taken.bind(("127.0.0.1", 0))
        taken.listen()
        login = Login(tmp_path, port=taken.getsockname()[1])
        login.run()
    assert "taken" in str(login.error)
    assert not any("generate-authcode" in line for line in login.lines)


@pytest.mark.parametrize(
    "redirect",
    [
        "http://localhost:45000/fyers",
        "https://localhost:{port}/fyers",
        "http://example.org:{port}/fyers",
        "https://trade.fyers.in/api-login/redirect-uri/index.html",
    ],
)
def test_a_redirect_uri_that_does_not_reach_this_listener_is_refused(
    tmp_path, redirect
):
    port = free_port()
    login = Login(tmp_path, port=port, redirect=redirect.format(port=port))
    login.run()
    assert "redirect_uri" in str(login.error)
    assert login.lines == []


def test_a_token_path_inside_the_repository_is_refused_before_any_login(tmp_path):
    login = Login(tmp_path)
    login.token_path = login.checkout / "token.json"
    login.run()
    assert "outside the repository" in str(login.error)
    assert login.lines == []


def test_the_auth_code_never_reaches_a_log(tmp_path, capfd):
    login = Login(tmp_path).start()
    login.browse(s="ok", auth_code="eyJ.secret-code", state=login.state)
    login.finish()
    out, err = capfd.readouterr()
    assert "eyJ.secret-code" not in out + err + "\n".join(login.lines)
    assert SECRET not in out + err + "\n".join(login.lines)


def test_fyers_text_is_escaped_before_it_reaches_the_page(tmp_path):
    login = Login(tmp_path).start()
    status, page = login.browse(
        s="error", code="-413", message="<script>alert(1)</script>", state=login.state
    )
    login.finish()
    assert status == 400
    assert "<script>" not in page
    assert "&lt;script&gt;" in page
