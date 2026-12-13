import json
import os
import shutil
import subprocess
import sys
import sysconfig
import zoneinfo
from pathlib import Path

from conftest import RESULTS, write_job

import ssp_worker
from ssp_worker.supervisor import environment

AUDITED = """
import json, runpy, sys
opened = []
def hook(event, args):
    if event == "open" and isinstance(args[0], str):
        opened.append([args[0], args[1] or "", args[2]])
sys.addaudithook(hook)
code = 0
try:
    runpy.run_module("ssp_worker.child", run_name="__main__", alter_sys=True)
except SystemExit as stopped:
    code = stopped.code
sys.stdout.write(json.dumps({"code": code, "opened": opened}))
"""
INPUTS = {
    "job.json",
    "view/view.json",
    "view/daily.parquet",
    "view/trades.parquet",
    "view/positions.parquet",
}
ENTROPY = Path("/dev/urandom")


def interpreter_roots():
    paths = sysconfig.get_paths()
    code = [paths[name] for name in ("stdlib", "platstdlib", "purelib", "platlib")]
    zipped = [entry for entry in sys.path if entry.endswith(".zip")]
    roots = code + zipped + list(zoneinfo.TZPATH)
    return [Path(root).resolve() for root in roots] + [
        Path(ssp_worker.__file__).resolve().parent
    ]


def under(path: Path, root: Path) -> bool:
    return path == root or root in path.parents


def interpreter_entropy(path: Path, flags: int) -> bool:
    return path == ENTROPY and flags & os.O_ACCMODE == os.O_RDONLY


def audited(folder):
    ran = subprocess.run(
        [sys.executable, "-I", "-c", AUDITED, str(folder)],
        cwd=folder,
        env=environment(folder),
        capture_output=True,
        text=True,
        timeout=120,
    )
    record = json.loads(ran.stdout)
    assert record["code"] == 0, ran.stderr
    return [
        (Path(path).resolve(), mode, flags) for path, mode, flags in record["opened"]
    ]


def outside_of(opened, folder):
    roots = interpreter_roots()
    return [
        str(path)
        for path, _, flags in opened
        if not under(path, folder.resolve())
        and not any(under(path, r) for r in roots)
        and not interpreter_entropy(path, flags)
    ]


def test_the_child_opens_nothing_outside_its_folder_but_the_interpreter_s_files(folder):
    write_job(folder)
    opened = audited(folder)
    assert outside_of(opened, folder) == []
    read = {
        path.relative_to(folder.resolve()).as_posix()
        for path, mode, _ in opened
        if under(path, folder.resolve()) and "r" in mode and "+" not in mode
    }
    assert read == INPUTS


def test_the_only_file_it_reads_beyond_its_folder_is_the_market_table_job_json_lists(
    folder, tmp_path
):
    table = tmp_path / "market" / "daily" / "NIFTY.parquet"
    table.parent.mkdir(parents=True)
    shutil.copy(RESULTS / "market" / "daily" / "NIFTY.parquet", table)
    write_job(folder, market={"name": "NIFTY", "path": str(table), "closed": []})
    opened = audited(folder)
    assert outside_of(opened, folder) == [str(table.resolve())]


def test_beside_it_the_child_reads_the_run_s_equity_job_json_lists(folder, tmp_path):
    equity = tmp_path / "runs" / "run" / "equity.parquet"
    equity.parent.mkdir(parents=True)
    shutil.copy(RESULTS / "run" / "equity.parquet", equity)
    write_job(folder, analyses=("exits",), equity=str(equity))
    opened = audited(folder)
    assert outside_of(opened, folder) == [str(equity.resolve())]
