import os
import shutil
import signal
import subprocess
import time
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[3] / "tools" / "fyers" / "progress.sh"
SERVING = "Serving http://127.0.0.1:45897"


def stub(folder: Path, name: str, body: str) -> None:
    path = folder / name
    path.write_text("#!/bin/sh\n" + body)
    path.chmod(0o755)


def start(tmp_path, ssh_body: str) -> tuple[subprocess.Popen, Path]:
    tools = tmp_path / "bin"
    tools.mkdir()
    record = tmp_path / "record"
    stub(
        tools,
        "ssh",
        f'echo $$ > "{record}.pid"\nprintf "%s\\n" "$@" > "{record}.ssh"\n{ssh_body}',
    )
    stub(tools, "xdg-open", f'printf "%s\\n" "$1" > "{record}.open"\n')
    env = {**os.environ, "PATH": f"{tools}:{os.environ['PATH']}"}
    script = subprocess.Popen(
        ["bash", str(SCRIPT)],
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        start_new_session=True,
    )
    return script, record


SERVER = f'echo "{SERVING}"\ncat >/dev/null\necho closed > "{{record}}.eof"\n'


def wait_for(path: Path) -> str:
    for _ in range(200):
        if path.exists() and path.read_text():
            return path.read_text()
        time.sleep(0.05)
    raise AssertionError(f"{path} never written")


def reap(script: subprocess.Popen) -> None:
    if script.poll() is None:
        os.killpg(script.pid, signal.SIGKILL)


def gone(pid: int) -> bool:
    for _ in range(100):
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            return True
        time.sleep(0.05)
    return False


def test_typing_stop_closes_the_servers_stdin_and_ends_ssh(tmp_path):
    record = tmp_path / "record"
    script, _ = start(tmp_path, SERVER.format(record=record))
    try:
        assert script.stdout.readline().startswith("Type stop")
        assert script.stdout.readline().strip() == SERVING
        assert wait_for(Path(f"{record}.open")).strip() == "http://localhost:45897"
        script.stdin.write("status\n")
        script.stdin.flush()
        time.sleep(1.5)
        assert script.poll() is None
        script.stdin.write("stop\n")
        script.stdin.flush()
        assert script.wait(timeout=20) == 0
    finally:
        reap(script)
    assert Path(f"{record}.eof").read_text().strip() == "closed"
    assert gone(int(Path(f"{record}.pid").read_text()))
    arguments = Path(f"{record}.ssh").read_text().splitlines()
    assert arguments[:4] == [
        "-L",
        "45897:127.0.0.1:45897",
        "-o",
        "ExitOnForwardFailure=yes",
    ]
    assert "beonedge" in arguments
    remote = arguments[-1]
    assert "cd /srv/dev_stack/HISTORICAL_DATA" in remote
    assert (
        "exec nice -n 10 python3 -B -u -m tools.fyers.progress --listen 45897 "
        "--out /srv/data/DATA_DOWNLOADER/OHLC" in remote
    )


def test_stop_ends_an_ssh_that_stays_up_after_the_server_has_gone(tmp_path):
    record = tmp_path / "record"
    lingering = f'echo "{SERVING}"\ncat >/dev/null\necho closed > "{record}.eof"\nexec sleep 60\n'
    script, _ = start(tmp_path, lingering)
    try:
        assert script.stdout.readline().startswith("Type stop")
        assert script.stdout.readline().strip() == SERVING
        script.stdin.write("stop\n")
        script.stdin.flush()
        started = time.monotonic()
        assert script.wait(timeout=20) == 0
        assert time.monotonic() - started < 10
    finally:
        reap(script)
    assert Path(f"{record}.eof").read_text().strip() == "closed"
    assert gone(int(Path(f"{record}.pid").read_text()))
    assert "ending it" in script.stdout.read()


def test_ctrl_c_ends_the_script_and_leaves_no_ssh_behind(tmp_path):
    record = tmp_path / "record"
    script, _ = start(tmp_path, SERVER.format(record=record))
    try:
        assert script.stdout.readline().startswith("Type stop")
        assert script.stdout.readline().strip() == SERVING
        os.killpg(script.pid, signal.SIGINT)
        assert script.wait(timeout=20) == 130
    finally:
        reap(script)
    assert gone(int(Path(f"{record}.pid").read_text()))


def test_ssh_failing_at_once_ends_the_script_without_waiting_for_stop(tmp_path):
    body = 'echo "bind [127.0.0.1]:45897: Address already in use" >&2\nexit 255\n'
    script, record = start(tmp_path, body)
    try:
        assert script.wait(timeout=20) == 255
    finally:
        reap(script)
    assert not Path(f"{record}.open").exists()


@pytest.mark.skipif(
    shutil.which("shellcheck") is None, reason="shellcheck is not on PATH"
)
def test_the_script_passes_shellcheck():
    done = subprocess.run(
        ["shellcheck", str(SCRIPT)], check=False, capture_output=True, text=True
    )
    assert done.returncode == 0, done.stdout
