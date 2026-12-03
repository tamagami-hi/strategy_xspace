import os
import shutil
import subprocess
import time
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[3] / "tools" / "fyers" / "login.sh"
ADDRESS = "https://api-t1.fyers.in/api/v3/generate-authcode?client_id=x&state=abc"


def stub(folder: Path, name: str, body: str) -> None:
    path = folder / name
    path.write_text("#!/bin/sh\n" + body)
    path.chmod(0o755)


def run(tmp_path, ssh_body: str) -> tuple[subprocess.CompletedProcess, Path]:
    tools = tmp_path / "bin"
    tools.mkdir()
    record = tmp_path / "record"
    stub(tools, "ssh", f'printf "%s\\n" "$@" > "{record}.ssh"\n{ssh_body}')
    stub(tools, "xdg-open", f'printf "%s\\n" "$1" > "{record}.open"\n')
    env = {**os.environ, "PATH": f"{tools}:{os.environ['PATH']}"}
    done = subprocess.run(
        ["bash", str(SCRIPT)],
        check=False,
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
    )
    return done, record


def test_the_script_forwards_one_port_and_runs_the_vps_login(tmp_path):
    done, record = run(tmp_path, f'echo "{ADDRESS}"\necho "Token saved"\nexit 0\n')
    assert done.returncode == 0, done.stderr
    arguments = Path(f"{record}.ssh").read_text().splitlines()
    assert arguments[:4] == [
        "-L",
        "45896:127.0.0.1:45896",
        "-o",
        "ExitOnForwardFailure=yes",
    ]
    assert "beonedge" in arguments
    remote = arguments[-1]
    assert "cd /srv/dev_stack/HISTORICAL_DATA" in remote
    assert "-m tools.fyers login --listen 45896" in remote


def test_the_printed_login_address_is_opened_in_the_browser(tmp_path):
    done, record = run(tmp_path, f'echo "{ADDRESS}"\nexit 0\n')
    assert done.returncode == 0
    opened = Path(f"{record}.open")
    for _ in range(100):
        if opened.exists() and opened.read_text():
            break
        time.sleep(0.05)
    assert opened.read_text().strip() == ADDRESS
    assert ADDRESS in done.stdout


def test_a_port_taken_on_the_laptop_ends_the_script_with_ssh_failing(tmp_path):
    body = 'echo "bind [127.0.0.1]:45896: Address already in use" >&2\nexit 255\n'
    done, record = run(tmp_path, body)
    assert done.returncode == 255
    assert not Path(f"{record}.open").exists()


def test_a_port_taken_on_the_vps_ends_the_script_non_zero(tmp_path):
    done, _ = run(tmp_path, 'echo "port 45896 is taken on this machine" >&2\nexit 1\n')
    assert done.returncode == 1


@pytest.mark.skipif(
    shutil.which("shellcheck") is None, reason="shellcheck is not on PATH"
)
def test_the_script_passes_shellcheck():
    done = subprocess.run(
        ["shellcheck", str(SCRIPT)], check=False, capture_output=True, text=True
    )
    assert done.returncode == 0, done.stdout
