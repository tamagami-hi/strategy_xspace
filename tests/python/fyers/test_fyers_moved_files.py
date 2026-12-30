import json
from datetime import date
from hashlib import sha256

import pytest
from fyers_chains import SENSEX, Plain, keep_expiries
from fyers_moved import (
    FRIDAY,
    HOLIDAY,
    LIVE,
    MONDAY,
    MOVED,
    OLD,
    THURSDAY,
    TUESDAY,
    WEEK,
    december,
    keep_masters,
    keep_option,
    master_row,
    pin,
    raw_files,
    sensex,
)
from test_fyers_cli import Run
from test_fyers_own_files import of_source

from tools.fyers.candles import decode
from tools.fyers.chainfile import decode_chain
from tools.fyers.ownfiles import OTHER_SOURCE
from tools.fyers.rawstore import Raw

RANGE = ("--from", f"{FRIDAY}", "--to", f"{TUESDAY}")
EXPIRIES = ("expiries", "--underlying", "SENSEX", *RANGE)
FRAMES = ("frames", "--stage", "1", *RANGE)
FNO = ("fno", "--exchange", "BSE", *RANGE)
ROWS = [master_row(december(LIVE[3]), THURSDAY)]
NAMED = "1MIN EXPIRY BSE SENSEX"
BESIDE = f"it is the nearest expiry after {WEEK}, which is CHAIN's"


WRONG = [
    f"{FRIDAY}/{HOLIDAY}",
    f"{FRIDAY}/{TUESDAY}",
    f"{FRIDAY}/{THURSDAY}",
    f"{MONDAY}/{THURSDAY}",
    f"{TUESDAY}/{THURSDAY}",
]


def as_before(run):
    raw = sensex(Raw(run.out, Plain()))
    keep_masters(raw, [])
    pin(run.out)
    for argv in (FRAMES, EXPIRIES, FNO):
        assert run(*argv) == 0, run.text
    return raw


@pytest.fixture
def run(tmp_path):
    run = Run(tmp_path)
    raw = as_before(run)
    keep_masters(raw, ROWS)
    run.lines.clear()
    return run


def later(out):
    folder = out / "1MIN/EXPIRY/BSE/SENSEX/2026"
    return sorted("/".join(p.parts[-2:])[:-4] for p in folder.glob("*/*.bin"))


def every(out):
    return {str(p): p.read_bytes() for p in (out / "1MIN").rglob("*.bin")}


REMOVED = [
    f"{HOLIDAY} (1 day, {FRIDAY}): {MOVED}",
    f"{TUESDAY} (1 day, {FRIDAY}): {MOVED}",
    f"{THURSDAY} (2 days, {MONDAY} to {TUESDAY}): {BESIDE}",
]


def test_the_files_of_a_date_that_is_no_expiry_go_and_are_named(run):
    assert later(run.out) == WRONG
    before = raw_files(run.out)
    assert run(*EXPIRIES) == 0, run.text
    assert later(run.out) == [f"{FRIDAY}/{THURSDAY}"]
    assert [line for line in run.lines if "removed 2" in line] == [
        f"{NAMED}: removed {text}" for text in REMOVED
    ]
    assert run.lines[-1].endswith("EXPIRY, 4 removed")
    path = run.out / f"1MIN/EXPIRY/BSE/SENSEX/2026/{FRIDAY}/{THURSDAY}.bin"
    header, frames = decode_chain(path.read_bytes(), Plain())
    assert header.expiry_date == f"{THURSDAY}"
    assert [strike // 100 for strike in frames[0].strikes] == list(LIVE)
    assert raw_files(run.out) == before


def test_a_second_run_removes_and_writes_nothing(run):
    run(*EXPIRIES)
    held = every(run.out)
    run.lines.clear()
    assert run(*EXPIRIES) == 0
    assert run.lines[-1] == f"0 day files written under {run.out}/1MIN/EXPIRY"
    assert every(run.out) == held


def test_a_dry_run_counts_them_and_touches_nothing(run):
    held = every(run.out)
    records = {p: p.read_bytes() for p in (run.out / "_state").rglob("*.json")}
    assert run(*EXPIRIES, "--dry-run") == 0, run.text
    assert run.lines == [
        *(f"{NAMED}: would remove {text}" for text in REMOVED),
        "4 day files would be removed. Nothing was written or removed",
    ]
    assert every(run.out) == held
    assert {p: p.read_bytes() for p in records} == records


@pytest.mark.parametrize(("day", "goes"), [(MONDAY, WRONG[3]), (TUESDAY, WRONG[4])])
def test_the_days_outside_the_range_stay(run, day, goes):
    argv = ("expiries", "--underlying", "SENSEX", "--from", f"{day}", "--to", f"{day}")
    assert run(*argv) == 0, run.text
    assert later(run.out) == [name for name in WRONG if name != goes]


def test_an_expiry_beside_no_such_date_keeps_every_file_it_has(run):
    folder = run.out / f"1MIN/EXPIRY/BSE/SENSEX/2026/{FRIDAY}"
    kept = folder / f"{WEEK}.bin"
    kept.write_bytes((folder / f"{THURSDAY}.bin").read_bytes())
    assert run(*EXPIRIES) == 0, run.text
    assert kept.is_file()


@pytest.mark.parametrize("dry", [(), ("--dry-run",)])
def test_a_file_of_another_source_stays_and_is_named(run, dry):
    path = run.out / f"1MIN/EXPIRY/BSE/SENSEX/2026/{FRIDAY}/{TUESDAY}.bin"
    of_source(path, "dhan")
    held = path.read_bytes()
    assert run(*EXPIRIES, *dry) == OTHER_SOURCE
    assert path.read_bytes() == held
    count = "3 day files would be removed" if dry else "3 removed"
    assert count in run.lines[-1]
    assert any(
        line.startswith("left as it is") and "dhan" in line for line in run.lines
    )


def test_without_a_moved_contract_nothing_goes(tmp_path):
    run = Run(tmp_path)
    as_before(run)
    held = later(run.out)
    assert run(*EXPIRIES) == 0
    assert later(run.out) == held == WRONG
    assert "removed" not in run.text


def expiries_in(out, day):
    path = out / f"1MIN/FNO/BSE/SENSEX/2026/{day}.bin"
    header, _ = decode(path.read_bytes(), Plain())
    return {i.symbol: (i.expiry, i.strike_paise // 100) for i in header.instruments}


def test_the_wide_file_names_the_expiry_the_masters_give(run):
    for day in (FRIDAY, MONDAY, TUESDAY):
        before = expiries_in(run.out, day)
        assert before[december(OLD[1])][0] == f"{TUESDAY}"
    assert run(*FNO) == 0, run.text
    for day in (FRIDAY, MONDAY, TUESDAY):
        held = expiries_in(run.out, day)
        assert {e for symbol, (e, _) in held.items() if "26DEC" in symbol} == {
            f"{THURSDAY}"
        }
        assert held[december(OLD[1])] == (f"{THURSDAY}", OLD[1])
    assert expiries_in(run.out, FRIDAY)["BSE:SENSEX26D2480000CE"][0] == f"{WEEK}"
    run.lines.clear()
    assert run(*FNO) == 0
    assert run.lines[-1].startswith("0 day files written")


def test_the_wide_file_keeps_a_live_futures_days(run):
    raw = Raw(run.out, Plain())
    keep_expiries(raw, SENSEX, [WEEK, HOLIDAY, TUESDAY], (HOLIDAY, TUESDAY))
    asked = {"endpoint": "history-oi", "window": (date(2026, 10, 1), TUESDAY)}
    keep_option(raw, "BSE:SENSEX26DECFUT", THURSDAY, (MONDAY, TUESDAY), **asked)
    assert run(*FNO) == 0, run.text
    for day in (MONDAY, TUESDAY):
        assert expiries_in(run.out, day)["BSE:SENSEX26DECFUT"][0] == f"{THURSDAY}"


def test_a_wide_record_without_a_moved_contract_stays_current(tmp_path):
    run = Run(tmp_path)
    raw = as_before(run)
    path = run.out / "_state/fno/BSE/SENSEX/2026.json"
    (part,) = json.loads(path.read_text())["parts"]
    lines = sorted(
        f"{key} {raw.done.place_of(key)} "
        for key in raw.done
        if key.startswith("1MIN/") and SENSEX in key and "/history/" not in key
        if raw.candles(key) > 0
    )
    assert part["answers"] == sha256("\n".join(["1", *lines]).encode()).hexdigest()


CHAIN = "1MIN CHAIN BSE SENSEX"
TOTAL = (
    "{} day files of {} of 2 chains would take another expiry; {} months or weekly "
    "contracts are kept under more than one. Nothing was written."
)
WEEKLY = (
    f"{CHAIN}: BSE:SENSEX26D2480000CE is kept under {WEEK} (1) and {HOLIDAY} (1), and "
    "nothing settles it"
)
TWICE = (
    f"{CHAIN}: BSE:SENSEX26DEC is kept under {HOLIDAY} (2) and {TUESDAY} (2) and "
    f"{THURSDAY} ({2 * len(LIVE)}), and nothing settles it"
)


def test_a_dry_run_of_frames_counts_the_chains_days_that_change(run):
    held = every(run.out)
    assert run(*FRAMES, "--dry-run") == 0, run.text
    assert run.lines == [
        f"{CHAIN}: expiry {TUESDAY} becomes {THURSDAY} (2 days, {MONDAY} to {TUESDAY})",
        f"{CHAIN}: {HOLIDAY} is no expiry: {MOVED}",
        f"{CHAIN}: {TUESDAY} is no expiry: {MOVED}",
        TOTAL.format(2, 1, 0),
    ]
    assert every(run.out) == held
    run(*FRAMES)
    run.lines.clear()
    assert run(*FRAMES, "--dry-run") == 0
    assert run.lines[-1].startswith("0 day files of 0 of 2 chains")


def test_a_dry_run_names_a_month_under_two_dates_that_no_master_settles(tmp_path):
    run = Run(tmp_path)
    raw = as_before(run)
    keep_option(raw, "BSE:SENSEX26D2480000CE", HOLIDAY, (FRIDAY,))
    run.lines.clear()
    assert run(*FRAMES, "--dry-run") == 0, run.text
    assert run.lines == [
        WEEKLY,
        TWICE,
        TOTAL.format(0, 0, 2),
    ]
    day = f"{THURSDAY}"
    assert run("frames", "--stage", "1", "--from", day, "--to", day, "--dry-run") == 0
    assert run.lines[-1] == TOTAL.format(0, 0, 0)


def test_a_dry_run_leaves_out_a_day_of_another_source(run):
    of_source(run.out / f"1MIN/CHAIN/BSE/SENSEX/2026/{MONDAY}.bin", "dhan")
    assert run(*FRAMES, "--dry-run") == 0, run.text
    assert f"(1 day, {TUESDAY})" in run.lines[0]
