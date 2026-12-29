import json
import shutil
from dataclasses import replace
from datetime import date

import pytest
from fyers_chains import DAY, NEAR, NIFTY, Plain, keep_chain, keep_expiries, keep_index
from fyers_fno import MON, TUE, bank
from fyers_later import AFTER, FIRST, OCTOBER, SECOND, files_of, keep_stock
from fyers_wide import TODAY
from fyers_world import at
from test_fyers_cli import Run
from test_fyers_daybars import nifty_day
from test_fyers_months import SBIN, keep_months, month
from tools.fyers.candles import U32, CandleHeader, decode, encode
from tools.fyers.chainfile import ChainHeader, decode_chain, encode_chain
from tools.fyers.ownfiles import OTHER_SOURCE, OwnFiles, source_of
from tools.fyers.rawstore import Raw

ACC = "NSE:ACC-EQ"
FAR = date(2026, 12, 8)
STAGE_8 = ("frames", "--stage", "8", "--from", f"{FIRST}", "--to", f"{AFTER}")
EXPIRIES = ("expiries", "--from", f"{DAY}", "--to", f"{DAY}")
FNO = ("fno", "--exchange", "NSE", "--from", f"{MON}", "--to", f"{TUE}")
ANOTHER = "left as they are, of another source"


@pytest.fixture
def run(tmp_path):
    run = Run(tmp_path)
    run.masters()
    (run.out / "_state").mkdir(exist_ok=True)
    (run.out / "_state" / "run.json").write_text(json.dumps({"date": f"{TODAY}"}))
    return run


def of_source(path, source):
    is_chain = b"candle-chain" in path.read_bytes()[:40]
    read, write = (decode_chain, encode_chain) if is_chain else (decode, encode)
    header, frames = read(path.read_bytes(), Plain())
    path.write_bytes(write(replace(header, source=source), frames, Plain()))
    return path.read_bytes()


def told(run, path, source):
    named = f"left as it is, its source is {source!r}: {path.parent}: {path.stem}"
    return named in run.lines


CANDLES = CandleHeader("1MIN", "2027-01-01", "FUTURES", "NSE", "NIFTY", "dhan", ())
CHAIN = ChainHeader(
    "1MIN", "2027-01-01", "NSE", "NIFTY", "2027-01-05", "fyers+dhan", "S", "V", 1
)


def test_the_source_is_read_from_both_kinds_of_file_and_from_no_other():
    candles, chain = encode(CANDLES, (), Plain()), encode_chain(CHAIN, (), Plain())
    assert source_of(candles) == "dhan" and source_of(chain) == "fyers+dhan"
    renamed = candles.replace(b"candles", b"cancels")
    for body in (b"", b"\x01\x00", renamed, U32.pack(9) + candles[: U32.size * 5]):
        assert source_of(body) is None


@pytest.mark.parametrize("source", ["dhan", "fyers+dhan", "FYERS", "fyers ", ""])
def test_only_a_file_of_exactly_its_own_source_is_replaced_or_removed(tmp_path, source):
    ours, theirs = tmp_path / "2026-12-30.bin", tmp_path / "2026-12-31.bin"
    kept = encode(replace(CANDLES, source=source), (), Plain())
    files = OwnFiles(Plain())
    for path, own in ((ours, True), (theirs, False)):
        data = encode(replace(CANDLES, source="fyers" if own else source), (), Plain())
        path.write_bytes(data)
        assert files.write(path, b"new") is own
    assert (ours.read_bytes(), theirs.read_bytes()) == (b"new", kept)
    assert not files.remove(theirs) and theirs.exists()
    ours.write_bytes(encode(replace(CANDLES, source="fyers"), (), Plain()))
    assert files.remove(ours) and not ours.exists() and not files.remove(ours)
    assert files.write(ours, b"where none was")
    assert list(files.lines()) == [
        f"left as it is, its source is {source!r}: {tmp_path}: 2026-12-31"
    ]


def test_a_file_whose_source_cannot_be_read_is_left_too(tmp_path):
    path = tmp_path / "2026-12-31.bin"
    path.write_bytes(b"\x01\x00")
    files, said = OwnFiles(Plain()), []
    assert not files.write(path, b"new") and path.read_bytes() == b"\x01\x00"
    assert files.told(said.append, "0 day files written") == OTHER_SOURCE
    assert said == [
        f"left as it is, its source cannot be read: {tmp_path}: 2026-12-31",
        f"0 day files written; 1 {ANOTHER}",
    ]


def test_frames_leaves_the_files_of_another_source_and_writes_the_rest(run):
    raw = Raw(run.out, Plain())
    keep_stock(raw, ACC, "ACC", ACC)
    (run.out / "_state" / "left-fno.txt").write_text(f"{ACC} {OCTOBER} {OCTOBER}\n")
    assert run(*STAGE_8) == 0, run.text
    names = sorted(files_of(run.out))
    chain, future = (
        run.out / f"1MIN/{kind}/NSE/ACC/{day:%Y}/{day}.bin"
        for kind, day in (("CHAIN", FIRST), ("FUTURES", SECOND))
    )
    kept = [of_source(chain, "dhan"), of_source(future, "fyers+dhan")]
    others = [run.out / name for name in names if run.out / name not in (chain, future)]
    before = [path.read_bytes() for path in others]
    for path in others:
        path.unlink()

    assert run(*STAGE_8) == OTHER_SOURCE, run.text

    assert [chain.read_bytes(), future.read_bytes()] == kept
    assert [path.read_bytes() for path in others] == before
    assert told(run, chain, "dhan") and told(run, future, "fyers+dhan")
    count = len(others)
    assert run.lines[-1] == (
        f"{count} day files written under {run.out}/1MIN; 2 {ANOTHER}"
    )


def test_expiries_leaves_a_file_of_another_source_and_names_its_day_every_time(run):
    raw = Raw(run.out, Plain())
    keep_index(raw, NIFTY, DAY, {at(DAY, 9, 15): 25_040.0})
    for expiry in (NEAR, FAR):
        keep_chain(raw, NIFTY, "NIFTY", expiry, [25_000, 25_050])
    keep_expiries(raw, NIFTY, [NEAR, FAR])
    assert run(*EXPIRIES) == 0, run.text
    path = run.out / f"1MIN/EXPIRY/NSE/NIFTY/2026/{DAY}/{FAR}.bin"
    kept = of_source(path, "dhan")
    shutil.rmtree(run.out / "_state" / "expiries")

    assert run(*EXPIRIES) == OTHER_SOURCE, run.text

    assert path.read_bytes() == kept and told(run, path, "dhan")
    why = f"not written, the file there is of another source: {FAR} (1 day, {DAY})"
    assert why in run.text
    count = f"0 day files written under {run.out}/1MIN/EXPIRY"
    assert run.lines[-1] == f"{count}; 1 {ANOTHER}"
    run.lines.clear()
    assert run(*EXPIRIES) == 0 and why in run.text
    assert path.read_bytes() == kept


def test_fno_leaves_a_file_of_another_source_and_writes_the_rest(run):
    bank(run.out)
    assert run(*FNO) == 0, run.text
    folder = run.out / "1MIN/FNO/NSE/BANKNIFTY/2026"
    kept = of_source(folder / f"{MON}.bin", "fyers+dhan")
    (folder / f"{TUE}.bin").unlink()

    assert run(*FNO) == OTHER_SOURCE, run.text

    assert (folder / f"{MON}.bin").read_bytes() == kept
    assert (folder / f"{TUE}.bin").is_file()
    assert told(run, folder / f"{MON}.bin", "fyers+dhan")
    assert f"{MON} keeps its older file: its source is 'fyers+dhan'" in run.text
    assert run.lines[-1].endswith(f"; 1 {ANOTHER}")


def test_fno_into_another_folder_leaves_out_the_day_the_store_has_of_another(
    run, tmp_path
):
    bank(run.out)
    assert run(*FNO) == 0, run.text
    name = f"1MIN/FNO/NSE/BANKNIFTY/2026/{MON}.bin"
    kept, trial = of_source(run.out / name, "fyers+dhan"), tmp_path / "trial"
    trial.mkdir()

    assert run(*FNO, "--into", str(trial)) == OTHER_SOURCE, run.text

    assert (run.out / name).read_bytes() == kept and not (trial / name).exists()
    assert (trial / name).with_name(f"{TUE}.bin").is_file()
    assert told(run, run.out / name, "fyers+dhan")


@pytest.mark.parametrize("again", [(), ("--again",)])
def test_days_leaves_a_year_file_of_another_source_and_writes_the_rest(run, again):
    for year in (2024, 2025):
        nifty_day(run.out, date(year, 3, 28), [(10, 10, 10, 10)])
    assert run("days") == 0, run.text
    folder = run.out / "1DAY/INDEX/NSE/NIFTY"
    kept = of_source(folder / "2024.bin", "dhan")
    (folder / "2025.bin").unlink()

    assert run("days", *again) == OTHER_SOURCE, run.text

    assert (folder / "2024.bin").read_bytes() == kept
    assert (folder / "2025.bin").is_file() and told(run, folder / "2024.bin", "dhan")


def test_months_leaves_a_year_file_of_another_source(run):
    window = (date(2006, 7, 20), date(2007, 7, 20))
    rows = [month(2006, 7), month(2007, 1)]
    keep_months(Raw(run.out, Plain()), SBIN, *window, rows)
    assert run("months") == 0, run.text
    path = run.out / "1MONTH/EQUITY/NSE/2006.bin"
    kept = of_source(path, "fyers 1D")
    assert run("months") == OTHER_SOURCE, run.text
    assert path.read_bytes() == kept and told(run, path, "fyers 1D")
    assert run.lines[-1] == f"1 year files written under {run.out}/1MONTH; 1 {ANOTHER}"
