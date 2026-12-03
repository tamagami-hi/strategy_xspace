import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

CHECKOUT = Path(__file__).resolve().parents[3]
SCRIPT = CHECKOUT / "tools" / "fyers" / "ship.sh"


def ship(tmp_path, *extra_ssh: str) -> tuple[subprocess.CompletedProcess, Path]:
    vps = tmp_path / "vps"
    tools = tmp_path / "bin"
    tools.mkdir()
    (tools / "ssh").write_text(
        "#!/bin/sh\n" + "".join(extra_ssh) + 'shift\nexec sh -c "$*"\n'
    )
    (tools / "ssh").chmod(0o755)
    python = tools / "python3"
    python.symlink_to(sys.executable)
    env = {
        **os.environ,
        "PATH": f"{tools}:{os.environ['PATH']}",
        "FYERS_VPS_FOLDER": str(vps),
    }
    done = subprocess.run(
        ["bash", str(SCRIPT), "HEAD"],
        check=False,
        env=env,
        capture_output=True,
        text=True,
        timeout=60,
        cwd=tmp_path,
    )
    return done, vps


def tracked() -> dict[str, bytes]:
    names = subprocess.run(
        [
            "git",
            "-C",
            str(CHECKOUT),
            "ls-tree",
            "-r",
            "--name-only",
            "HEAD",
            "tools/fyers",
        ],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.split()
    show = ["git", "-C", str(CHECKOUT), "show"]
    return {
        n: subprocess.run([*show, f"HEAD:{n}"], check=True, capture_output=True).stdout
        for n in names
    }


def test_the_copy_equals_the_committed_code_and_the_dry_run_runs_there(tmp_path):
    done, vps = ship(tmp_path)
    assert done.returncode == 0, done.stderr
    copied = {
        str(p.relative_to(vps)): p.read_bytes()
        for p in (vps / "tools" / "fyers").rglob("*")
        if p.is_file() and "__pycache__" not in p.parts
    }
    assert copied == tracked()
    assert "file for file" in done.stdout
    assert "Total:" in done.stdout and "Nothing was called." in done.stdout
    assert not any((vps / "tools" / "fyers").rglob("__pycache__"))


def test_a_file_there_that_main_lacks_fails_the_check_and_is_kept(tmp_path):
    stray = tmp_path / "vps" / "tools" / "fyers" / "credentials.json"
    stray.parent.mkdir(parents=True)
    stray.write_text("{}")
    done, _ = ship(tmp_path)
    assert done.returncode == 1
    assert "differs" in done.stderr
    assert stray.exists()
    assert "Total:" not in done.stdout


def test_a_failed_copy_stops_before_the_dry_run(tmp_path):
    done, _ = ship(tmp_path, 'case "$*" in *"tar -x"*) exit 2;; esac\n')
    assert done.returncode != 0
    assert "Total:" not in done.stdout


@pytest.mark.skipif(
    shutil.which("shellcheck") is None, reason="shellcheck is not on PATH"
)
def test_the_script_passes_shellcheck_at_warning_severity():
    done = subprocess.run(
        ["shellcheck", "--severity=warning", str(SCRIPT)],
        check=False,
        capture_output=True,
        text=True,
    )
    assert done.returncode == 0, done.stdout


def test_code_main_has_dropped_is_removed_from_the_copy_and_named(tmp_path):
    stale = tmp_path / "vps" / "tools" / "fyers" / "planner.py"
    stale.parent.mkdir(parents=True)
    stale.write_text("print('old')\n")
    done, _ = ship(tmp_path)
    assert done.returncode == 0, done.stderr
    assert not stale.exists()
    assert "tools/fyers/planner.py" in done.stdout
    assert "Total:" in done.stdout
