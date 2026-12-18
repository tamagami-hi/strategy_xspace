import os
import shutil
import subprocess
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path

from tools.fyers.ist import IST

CHECKOUT = Path(__file__).resolve().parents[3]
SCRIPT = CHECKOUT / "tools" / "fyers" / "after-login.sh"
LISTS = ("2026-11", "2023-05", "2020-03")
LOGIN = int(datetime(2026, 12, 18, 10, 0, tzinfo=IST).timestamp())

PYTHON = """#!/bin/sh
printf '%s\\n' "$*" >> "$CALLS"
sub=""
found=""
for arg; do
  if [ -n "$found" ] && [ -z "$sub" ]; then sub="$arg"; fi
  [ "$arg" = "tools.fyers" ] && found=1
done
if [ "$sub" = masters ] && [ -n "${OVERWRITE:-}" ]; then
  printf 'echo broken\\nexit 9\\n' > "$OVERWRITE"
fi
code=0
file="$CODES/$sub"
if [ -s "$file" ]; then
  code="$(head -n 1 "$file")"
  tail -n +2 "$file" > "$file.next"
  mv "$file.next" "$file"
fi
echo "stub $sub exit $code"
exit "$code"
"""

DATE = """#!/bin/sh
if [ "$#" -eq 1 ] && [ "$1" = "+%s" ]; then
  echo "$FAKE_NOW"
  exit 0
fi
exec {real} "$@"
"""

SLEEP = """#!/bin/sh
printf 'sleep %s\\n' "$1" >> "$CALLS"
"""


def stub(folder: Path, name: str, body: str) -> None:
    path = folder / name
    path.write_text(body)
    path.chmod(0o755)


@dataclass
class Loop:
    root: Path
    script: Path = SCRIPT

    def __post_init__(self) -> None:
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.out = self.root / "out"
        self.token = self.root / "token.json"
        self.lists = self.root / "lists"
        self.codes = self.root / "codes"
        self.calls = self.root / "calls"
        self.codes.mkdir()
        self.lists.mkdir()
        for name in LISTS:
            (self.lists / f"greeks-again-list-{name}.json").write_text("{}")
        stub(self.bin, "python3", PYTHON)
        stub(self.bin, "date", DATE.format(real=shutil.which("date")))
        stub(self.bin, "sleep", SLEEP)
        self.now = LOGIN + 60
        self.login(LOGIN)

    def login(self, at: int) -> None:
        self.token.write_text("{}")
        os.utime(self.token, (at, at))

    def codes_for(self, command: str, *codes: int) -> None:
        (self.codes / command).write_text("".join(f"{c}\n" for c in codes))

    def env(self, **extra: str) -> dict[str, str]:
        return {
            **os.environ,
            "PATH": f"{self.bin}:{os.environ['PATH']}",
            "FYERS_OUT": str(self.out),
            "FYERS_TOKEN": str(self.token),
            "FYERS_GREEKS_LISTS": str(self.lists),
            "CALLS": str(self.calls),
            "CODES": str(self.codes),
            "FAKE_NOW": str(self.now),
            **extra,
        }

    def start(self, **extra: str) -> subprocess.Popen:
        return subprocess.Popen(
            ["bash", str(self.script), "--once"],
            env=self.env(**extra),
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )

    def once(self, **extra: str) -> subprocess.CompletedProcess:
        return subprocess.run(
            ["bash", str(self.script), "--once"],
            env=self.env(**extra),
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )

    def asked(self) -> list[str]:
        if not self.calls.exists():
            return []
        lines = self.calls.read_text().splitlines()
        return [line.replace("-B -u -m tools.fyers ", "") for line in lines]

    def list_path(self, name: str) -> str:
        return str(self.lists / f"greeks-again-list-{name}.json")

    def marker(self, name: str) -> Path:
        return self.out / "_state" / "after-login" / f"greeks-again-list-{name}.done"

    @property
    def log(self) -> str:
        path = self.out / "_state" / "after-login.log"
        return path.read_text() if path.exists() else ""

    @property
    def last(self) -> str:
        return (self.out / "_state" / "after-login.last").read_text().strip()

    def round(self) -> list[str]:
        out, token = self.out, self.token
        paced = "--workers 3 --per-minute 300"
        return [
            f"masters --out {out}",
            f"seconds {paced} --out {out} --token {token}",
            *(
                f"greeks-again --list {self.list_path(n)} --out {out} --token {token} "
                f"{paced}"
                for n in LISTS
            ),
        ]
