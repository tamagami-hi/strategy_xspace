import json
from datetime import datetime
from urllib.parse import parse_qs, urlencode, urlsplit

import pytest
from fyers_world import fixture, reply
from tools.fyers.cli import main
from tools.fyers.credentials import REDIRECT_URI, Token, save_token
from tools.fyers.ist import IST, token_expiry
from world_nifty import nifty_world

NOW = datetime(2026, 12, 3, 9, 5, tzinfo=IST)
APP_ID = "SPXXXXE7-100"
SECRET = "K1T2S3"
SMALL = [
    "--from",
    "2026-09-01",
    "--to",
    "2026-09-04",
    "--underlying",
    "NIFTY",
    "--strikes",
    "2",
]


class Run:
    def __init__(self, tmp_path, send=None, read=None, now=NOW):
        self.home = tmp_path / "home"
        self.home.mkdir(exist_ok=True)
        self.out = tmp_path / "data"
        self.lines = []
        self.send = send or self.no_network
        self.read = read
        self.now = now
        self.environ = {
            "FYERS_CREDENTIALS": str(self.home / "fyers.json"),
            "FYERS_TOKEN": str(self.home / "token.json"),
            "FYERS_OUT": str(self.out),
        }
        self.checkout = tmp_path / "checkout"

    @staticmethod
    def no_network(*_):
        raise AssertionError("nothing may be called")

    def __call__(self, *argv):
        return main(
            list(argv),
            environ=self.environ,
            now=lambda: self.now,
            send=self.send,
            read=self.read,
            write=self.lines.append,
            sleep=lambda seconds: None,
            repository=self.checkout,
        )

    @property
    def text(self):
        return "\n".join(self.lines)

    def credentials(self):
        (self.home / "fyers.json").write_text(
            json.dumps({"app_id": APP_ID, "app_secret": SECRET})
        )

    def token(self, issued=NOW):
        token = Token(APP_ID, "eyJ.access", issued, token_expiry(issued))
        save_token(self.home / "token.json", token, repository=self.checkout)


def test_the_dry_run_counts_the_first_slice_and_calls_nothing(tmp_path):
    run = Run(tmp_path)
    assert run("plan", "--dry-run") == 0
    assert "NIFTY 2026-09-01 to 2026-11-30: 888 requests" in run.text
    assert "SENSEX 2026-09-01 to 2026-11-30: 888 requests" in run.text
    assert "India VIX 2026-09-01 to 2026-11-30: 1 request" in run.text
    assert "Total: 1777 requests, 4.4 minutes at 400 a minute" in run.text
    assert "Nothing was called." in run.text


def test_the_dry_run_back_to_the_first_dates(tmp_path):
    run = Run(tmp_path)
    assert run("plan", "--dry-run", "--from", "first") == 0
    assert "NIFTY 2018-10-10 to 2026-11-30:" in run.text
    assert "SENSEX 2023-08-07 to 2026-11-30:" in run.text
    assert "India VIX 2018-10-10 to 2026-11-30:" in run.text


def test_plan_only_runs_dry(tmp_path):
    with pytest.raises(SystemExit):
        Run(tmp_path)("plan")


def test_download_without_a_token_asks_for_a_login_and_calls_nothing(tmp_path):
    run = Run(tmp_path)
    assert run("download", *SMALL) == 3
    assert "log in" in run.text


def test_download_with_an_expired_token_asks_for_a_new_login(tmp_path):
    run = Run(tmp_path, now=datetime(2026, 12, 4, 6, 31, tzinfo=IST))
    run.token(issued=NOW)
    assert run("download", *SMALL) == 3
    assert "log in again" in run.text


def test_download_needs_a_folder_for_the_data(tmp_path):
    run = Run(tmp_path)
    run.token()
    del run.environ["FYERS_OUT"]
    assert run("download", *SMALL) == 1
    assert "FYERS_OUT" in run.text


def test_a_login_saves_the_token_and_reports_its_expiry_without_the_secret(tmp_path):
    def read(prompt):
        address = next(line for line in run.lines if "generate-authcode" in line)
        state = parse_qs(urlsplit(address.strip()).query)["state"][0]
        return f"{REDIRECT_URI}?{urlencode({'s': 'ok', 'code': 200, 'auth_code': 'eyJ.a', 'state': state})}"

    run = Run(
        tmp_path, send=lambda *_: reply(fixture("validate_authcode_ok.json")), read=read
    )
    run.credentials()
    assert run("login") == 0
    assert "2026-12-04 06:30 IST" in run.text
    assert SECRET not in run.text
    saved = json.loads((run.home / "token.json").read_text())
    assert saved["access_token"].startswith("eyJ0eXAiOi")


def test_a_login_with_another_state_saves_nothing(tmp_path):
    def read(prompt):
        return f"{REDIRECT_URI}?s=ok&auth_code=eyJ.a&state=forged"

    run = Run(tmp_path, read=read)
    run.credentials()
    assert run("login") == 1
    assert "state" in run.text
    assert not (run.home / "token.json").exists()


def test_a_login_needs_the_credentials_file(tmp_path):
    run = Run(tmp_path, read=lambda prompt: "")
    assert run("login") == 1
    assert "no credentials file" in run.text


def test_download_then_status(tmp_path):
    world = nifty_world()
    run = Run(tmp_path, send=world.send)
    run.token()
    assert run("download", *SMALL) == 0
    assert SECRET not in run.text and "eyJ.access" not in run.text
    run.lines.clear()
    assert run("status") == 0
    assert "Token: valid until 2026-12-04 06:30 IST" in run.text
    assert "Answers kept: 26 (26 ok, 0 no data)" in run.text
    assert "Failing: 1 request, asked again on the next download" in run.text
    assert "Gaps: 2 minutes missing in 2 windows" in run.text
    assert (
        "Weekdays without any spot candle: 1, a holiday or missing (unknown)"
        in run.text
    )
    assert "Rate-limit answers today: 0" in run.text


def test_a_token_rejected_mid_run_stops_with_log_in_again(tmp_path):
    world = nifty_world()
    world.token_dies_after = 3
    run = Run(tmp_path, send=world.send)
    run.token()
    assert run("download", *SMALL) == 3
    assert "log in again" in run.text


def test_a_second_rate_limit_answer_stops_the_day(tmp_path):
    def send(*_):
        return reply({"s": "error", "code": -429, "message": "rate limit"}, 429)

    run = Run(tmp_path, send=send)
    run.token()
    assert run("download", *SMALL) == 4
    assert "tomorrow" in run.text


def test_a_login_over_the_forwarded_port_saves_the_token(tmp_path):
    import socket
    import threading
    import urllib.request

    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    run = Run(tmp_path, send=lambda *_: reply(fixture("validate_authcode_ok.json")))
    redirect = f"http://localhost:{port}/"
    (run.home / "fyers.json").write_text(
        json.dumps({"app_id": APP_ID, "app_secret": SECRET, "redirect_uri": redirect})
    )
    codes = []
    worker = threading.Thread(
        target=lambda: codes.append(run("login", "--listen", str(port)))
    )
    worker.start()
    for _ in range(100):
        if any("generate-authcode" in line for line in run.lines):
            break
        threading.Event().wait(0.05)
    address = next(line for line in run.lines if "generate-authcode" in line)
    state = parse_qs(urlsplit(address.strip()).query)["state"][0]
    query = urlencode({"s": "ok", "auth_code": "eyJ.a", "state": state})
    with urllib.request.urlopen(
        f"http://127.0.0.1:{port}/?{query}", timeout=10
    ) as page:
        assert page.status == 200
    worker.join(15)
    assert codes == [0]
    assert "2026-12-04 06:30 IST" in run.text
    assert SECRET not in run.text
