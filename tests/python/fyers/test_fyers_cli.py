import json
import socket
import threading
import urllib.request
from datetime import datetime
from urllib.parse import parse_qs, urlencode, urlsplit

import pytest
from fyers_wide import TODAY, world
from fyers_world import FIXTURES, fixture, reply
from tools.fyers.cli import main
from tools.fyers.credentials import REDIRECT_URI, Token, save_token
from tools.fyers.ist import IST, token_expiry
from tools.fyers.masters import NAMES, url_of
from tools.fyers.rawstore import Raw
from tools.fyers.transport import Reply

NOW = datetime(2026, 12, 3, 9, 5, tzinfo=IST)
APP_ID = "SPXXXXE7-100"
SECRET = "K1T2S3"


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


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
            codec=Plain,
            candles=lambda level=None: Plain(),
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

    def masters(self):
        raw = Raw(self.out, Plain())
        for name in NAMES:
            data = (FIXTURES / f"master_{name}.csv").read_bytes()
            raw.keep_file(f"masters/{TODAY}/{name}", ".csv", data)


def test_the_dry_run_without_masters_counts_the_first_stage_and_calls_nothing(tmp_path):
    run = Run(tmp_path)
    assert run("plan", "--dry-run") == 0
    assert "Stage 1 NIFTY and SENSEX: 1MIN ~" in run.text
    assert "Stages 2 to 4 need the symbol masters" in run.text
    assert "Total: ~" in run.text and "Nothing was called." in run.text


def test_the_dry_run_counts_each_stage_and_each_step(tmp_path):
    run = Run(tmp_path)
    run.masters()
    assert run("plan", "--dry-run") == 0
    for stage in (
        "Stage 1 NIFTY and SENSEX",
        "Stage 2 other indices",
        "Stage 3 NSE cash",
        "Stage 4 stock F&O",
    ):
        assert f"{stage}: 1MIN" in run.text
    coarser = next(line for line in run.text.splitlines() if line.startswith("Stage 5"))
    for step in (
        "3MIN",
        "5MIN",
        "10MIN",
        "15MIN",
        "30MIN",
        "60MIN",
        "120MIN",
        "240MIN",
        "1DAY",
        "1MONTH",
    ):
        assert f"{step} >=" in coarser
    assert "need the symbol masters" not in run.text


def test_plan_only_runs_dry(tmp_path):
    with pytest.raises(SystemExit):
        Run(tmp_path)("plan")


def test_masters_are_fetched_from_fyers_public_files_and_kept_raw(tmp_path):
    asked = []

    def send(method, url, headers, body):
        asked.append((url, headers))
        name = url.rsplit("/", 1)[1].removesuffix(".csv")
        return Reply(200, (FIXTURES / f"master_{name}.csv").read_bytes().decode())

    run = Run(tmp_path, send=send)
    assert run("masters") == 0
    assert [url for url, _ in asked] == [url_of(name) for name in NAMES]
    assert all(headers == {} for _, headers in asked)
    assert (run.out / f"_raw/masters/{TODAY}/NSE_FO.csv").read_bytes() == (
        FIXTURES / "master_NSE_FO.csv"
    ).read_bytes()
    assert "NSE_CM: 6 listings, 1 rows unread" in run.text
    folders = sorted(p.name for p in run.out.iterdir())
    assert folders == sorted(
        [
            "1MIN",
            "3MIN",
            "5MIN",
            "10MIN",
            "15MIN",
            "30MIN",
            "60MIN",
            "120MIN",
            "240MIN",
            "1DAY",
            "1MONTH",
            "_raw",
            "_coverage",
            "_state",
        ]
    )


def test_a_master_that_does_not_answer_200_stops_the_fetch(tmp_path):
    run = Run(tmp_path, send=lambda *_: Reply(503, "busy"))
    assert run("masters") == 1
    assert "503" in run.text


def test_download_without_a_token_asks_for_a_login_and_calls_nothing(tmp_path):
    run = Run(tmp_path)
    assert run("download") == 3
    assert "log in" in run.text


def test_download_with_an_expired_token_asks_for_a_new_login(tmp_path):
    run = Run(tmp_path, now=datetime(2026, 12, 4, 6, 31, tzinfo=IST))
    run.token(issued=NOW)
    assert run("download") == 3
    assert "log in again" in run.text


def test_download_without_masters_says_to_fetch_them_first(tmp_path):
    run = Run(tmp_path)
    run.token()
    assert run("download") == 1
    assert "run python -m tools.fyers masters" in run.text


def test_download_needs_a_folder_for_the_data(tmp_path):
    run = Run(tmp_path)
    run.token()
    del run.environ["FYERS_OUT"]
    assert run("download") == 1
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


def test_download_the_first_stage_then_status(tmp_path):
    wide = world()
    run = Run(tmp_path, send=wide.send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 0
    assert SECRET not in run.text and "eyJ.access" not in run.text
    assert list((run.out / "_state/runs").iterdir())
    run.lines.clear()
    assert run("status") == 0
    assert "Token: valid until 2026-12-04 06:30 IST" in run.text
    assert f"Masters: {TODAY}" in run.text
    assert "By step: 1MIN" in run.text
    assert "Failing: 1 request, asked again on the next download" in run.text
    assert "Rate-limit breaches today: 0 (a run stops at 2)" in run.text
    assert "missing in 2 series (_state/gaps.jsonl)" in run.text


def test_a_token_rejected_mid_run_stops_with_log_in_again(tmp_path):
    def send(*_):
        return reply({"s": "error", "code": -8, "message": "expired"}, 401)

    run = Run(tmp_path, send=send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 3
    assert "log in again" in run.text


def test_a_second_rate_limit_answer_stops_the_day(tmp_path):
    def send(*_):
        return reply({"s": "error", "code": -429, "message": "rate limit"}, 429)

    run = Run(tmp_path, send=send)
    run.token()
    run.masters()
    assert run("download") == 4
    assert "tomorrow" in run.text
    assert "2 rate-limit breaches today" in run.text


def test_a_login_over_the_forwarded_port_saves_the_token(tmp_path):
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


def test_a_resume_on_a_later_day_asks_fyers_nothing_new(tmp_path):
    first = world()
    run = Run(tmp_path, send=first.send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 0
    later = world()
    run.send = later.send
    run.now = datetime(2026, 12, 4, 9, 5, tzinfo=IST)
    run.token(issued=run.now)
    assert run("download", "--stage", "1") == 0
    assert [q["symbol"] for _, q in later.calls] == ["NSE:INDIAVIX-INDEX"]
    run.lines.clear()
    assert run("status") == 0
    assert "Run date: 2026-12-03" in run.text


def test_a_run_begun_before_the_date_was_pinned_keeps_its_own_date(tmp_path):
    first = world()
    run = Run(tmp_path, send=first.send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 0
    (run.out / "_state/run.json").unlink()
    later = world()
    run.send = later.send
    run.now = datetime(2026, 12, 5, 9, 5, tzinfo=IST)
    run.token(issued=run.now)
    assert run("download", "--stage", "1") == 0
    assert [q["symbol"] for _, q in later.calls] == ["NSE:INDIAVIX-INDEX"]
    assert json.loads((run.out / "_state/run.json").read_text()) == {
        "date": "2026-12-03"
    }


def test_frames_and_the_check_run_from_the_command_line(tmp_path):
    from tickvault_days import TICKVAULT, archive_day

    if not TICKVAULT.is_dir():
        pytest.skip("tickvault's repository is not here")
    from datetime import date

    from fyers_world import at

    wide = world()
    run = Run(tmp_path, send=wide.send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 0
    run.lines.clear()
    assert (
        run("frames", "--stage", "1", "--from", "2026-11-26", "--to", "2026-11-26") == 0
    )
    assert (run.out / "1MIN/CHAIN/NSE/NIFTY/2026/2026-11-26.bin").is_file()
    assert not (run.out / "1MIN/FNO").exists()
    assert "day files written" in run.text
    day = date(2026, 11, 26)
    seconds = [(at(day, 9, 15 + n) + 30, 1050, 1050, 1050) for n in range(3)]
    archive = tmp_path / "ARCHIVE"
    archive_day(
        archive / "INDICES/NIFTY/2026-11-26.bin", seconds, day, date(2026, 12, 1)
    )
    run.lines.clear()
    assert (
        run(
            "check",
            "--day",
            "2026-11-26",
            "--underlying",
            "NIFTY",
            "--archive",
            str(archive),
        )
        == 0
    )
    report = json.loads((run.out / "_state/checks/2026-11-26-NIFTY.json").read_text())
    assert report["spot"]["equal"] == 3
    assert report["options"]["2500000CE"]["equal"] == 3
    assert report["options"]["2510000CE"]["apart"] == 3
    assert "Spot: 3 minutes compared, 3 equal" in run.text


def test_eight_workers_through_the_command_line_keep_what_one_keeps(tmp_path):
    def download(folder, workers):
        folder.mkdir()
        wide = world()
        run = Run(folder, send=wide.send)
        run.token()
        run.masters()
        assert run("download", "--stage", "1", "--workers", str(workers)) == 0
        return run.out, wide

    def kept(out):
        files = {
            str(p.relative_to(out)): p.read_bytes()
            for p in sorted(out.rglob("*"))
            if p.is_file() and "_state" not in p.parts
        }
        logs = {
            name: sorted((out / "_state" / name).read_text().splitlines())
            for name in (
                "checkpoints.jsonl",
                "gaps.jsonl",
                "errors.jsonl",
                "run.json",
                "requests.json",
            )
        }
        return files, logs

    one, alone = download(tmp_path / "one", 1)
    eight, pooled = download(tmp_path / "eight", 8)
    assert kept(eight) == kept(one)
    assert sorted(map(repr, pooled.calls)) == sorted(map(repr, alone.calls))


def test_a_per_minute_cap_reaches_the_limiter_and_never_goes_above_400(
    tmp_path, monkeypatch
):
    from tools.fyers import commands

    seen = []
    real = commands.Limiter

    def spy(*args, **kwargs):
        seen.append(kwargs.get("per_minute"))
        return real(*args, **kwargs)

    monkeypatch.setattr(commands, "Limiter", spy)
    wide = world()
    run = Run(tmp_path, send=wide.send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1", "--per-minute", "360") == 0
    assert run("download", "--stage", "1") == 0
    assert seen == [360, 400]
    for bad in ("401", "0"):
        run.lines.clear()
        assert run("download", "--stage", "1", "--per-minute", bad) != 0
        assert "--per-minute must be from 1 to 400" in run.text
