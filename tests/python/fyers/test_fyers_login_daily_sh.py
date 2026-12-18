import os
import subprocess
from pathlib import Path

CHECKOUT = Path(__file__).resolve().parents[3]
LOGIN = CHECKOUT / "tools" / "fyers" / "login.sh"
LOOP = CHECKOUT / "tools" / "fyers" / "after-login.sh"
ADDRESS = "https://api-t1.fyers.in/api/v3/generate-authcode?client_id=x&state=abc"

SSH = f"""#!/bin/sh
printf '%s\\n' "$@" > "$RECORD.ssh"
echo "{ADDRESS}"
for last; do :; done
inner="${{last#bash -lc }}"
eval "set -- $inner"
exec sh -c "$1"
"""

PYTHON = """#!/bin/sh
echo "Token saved to the token file"
exit "$LOGIN_EXIT"
"""

TMUX = """#!/bin/sh
printf '%s\\n' "$*" >> "$RECORD.tmux"
if [ "$1" = has-session ]; then exit "$SESSION_ABSENT"; fi
exit 0
"""


def stub(folder: Path, name: str, body: str) -> None:
    path = folder / name
    path.write_text(body)
    path.chmod(0o755)


def log_in(tmp_path, login_exit: int, session_absent: int):
    tools = tmp_path / "bin"
    tools.mkdir()
    record = tmp_path / "record"
    stub(tools, "ssh", SSH)
    stub(tools, "python3", PYTHON)
    stub(tools, "tmux", TMUX)
    stub(tools, "xdg-open", "#!/bin/sh\n")
    env = {
        **os.environ,
        "PATH": f"{tools}:{os.environ['PATH']}",
        "RECORD": str(record),
        "LOGIN_EXIT": str(login_exit),
        "SESSION_ABSENT": str(session_absent),
        "FYERS_VPS_FOLDER": str(CHECKOUT),
    }
    done = subprocess.run(
        ["bash", str(LOGIN)],
        check=False,
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
    )
    tmux = Path(f"{record}.tmux")
    called = tmux.read_text().splitlines() if tmux.exists() else []
    remote = Path(f"{record}.ssh").read_text().splitlines()[-1]
    return done, called, remote


def test_a_login_starts_the_daily_session_when_it_is_absent(tmp_path):
    done, called, _ = log_in(tmp_path, login_exit=0, session_absent=1)

    assert done.returncode == 0, done.stderr
    assert called == [
        "has-session -t =fyers-daily",
        f"new-session -d -s fyers-daily bash -l '{LOOP}'",
    ]
    assert "fyers-daily started" in done.stdout


def test_a_login_leaves_a_running_daily_session_alone_and_says_so(tmp_path):
    done, called, _ = log_in(tmp_path, login_exit=0, session_absent=0)

    assert done.returncode == 0, done.stderr
    assert called == ["has-session -t =fyers-daily"]
    assert "fyers-daily already runs" in done.stdout


def test_a_failed_login_starts_nothing(tmp_path):
    done, called, remote = log_in(tmp_path, login_exit=1, session_absent=1)

    assert "tools/fyers/after-login.sh start" in remote
    assert done.returncode == 1
    assert called == []
