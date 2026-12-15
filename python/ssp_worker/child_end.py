import os
import signal
from pathlib import Path

from ssp_worker.inputs import INPUT_REFUSED, MEMORY_EXCEEDED
from ssp_worker.job_record import Limits

TAIL_BYTES = 4096
FAILED_TO_MAP = (signal.SIGSEGV, signal.SIGABRT)


def last_line(path: Path) -> tuple[str, str]:
    try:
        with open(path, "rb") as file:
            file.seek(0, os.SEEK_END)
            file.seek(max(0, file.tell() - TAIL_BYTES))
            tail = file.read().decode(errors="replace")
    except FileNotFoundError:
        return "", ""
    lines = [line for line in tail.splitlines() if line.strip()]
    return tail, (lines[-1].strip() if lines else "")


def over_memory(limits: Limits) -> str:
    return f"exceeded its memory limit, SSP_WORKER_MEMORY_MIB={limits.memory_mib}"


def ended_with(code: int, line: str, limits: Limits) -> str:
    if code == INPUT_REFUSED and line:
        return line
    if code == MEMORY_EXCEEDED:
        return f"the analysis {over_memory(limits)}"
    if code == -signal.SIGXCPU:
        return (
            "the analysis exceeded its CPU limit, "
            f"SSP_WORKER_CPU_SECONDS={limits.cpu_seconds}"
        )
    if code == -signal.SIGXFSZ:
        return "the analysis exceeded its file size limit, 2 GiB"
    last = f"; its last line: {line}" if line else ""
    if -code in FAILED_TO_MAP:
        name = signal.Signals(-code).name
        return (
            f"the analysis most likely {over_memory(limits)}: the child was killed "
            f"by signal {-code} ({name}) under that address-space limit{last}"
        )
    if code < 0:
        return f"the child was killed by signal {-code}{last}"
    said = f": {line}" if line else ""
    return f"the child exited with code {code}{said}"
