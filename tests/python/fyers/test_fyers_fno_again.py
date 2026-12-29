from datetime import date

import pytest
from fyers_chains import Plain, keep_expiries, option_row
from fyers_fno import (
    CRUDE,
    FAR,
    FRI,
    MON,
    THU,
    TUE,
    WED,
    bank,
    day_files,
    fno,
    future,
    option,
    path_of,
    read_day,
    record,
    symbols,
)
from fyers_world import at
from tools.fyers.candles import CandleHeader, Instrument, encode
from tools.fyers.dayfile import frames_of
from tools.fyers.fnorecords import Range
from tools.fyers.kept import candle_rows
from tools.fyers.rawstore import Raw

CALL = "NSE:BANKNIFTY26NOV50000CE"


@pytest.fixture
def banked(tmp_path):
    bank(tmp_path)
    return tmp_path


def marks(out):
    return {p: p.stat().st_ino for p in (out / "1MIN").rglob("*.bin")}


def test_a_second_run_reads_no_answer_and_writes_nothing(banked):
    fno(banked)
    before = marks(banked)
    outcome, said, read = fno(banked)
    assert (outcome.written, outcome.kept) == (0, 4)
    assert [file for file in read if file.startswith("1MIN")] == []
    assert marks(banked) == before
    assert said == ["1MIN FNO NSE BANKNIFTY 2026: 4 day files were up to date"]


def test_a_new_answer_writes_only_the_days_it_changes(banked):
    fno(banked)
    before = marks(banked)
    raw = Raw(banked, Plain())
    option(raw, FAR, "NSE:BANKNIFTY26D0351000PE", [at(WED, 9, 15)])
    outcome, _, _ = fno(banked)
    changed = [
        path.stem for path, mark in marks(banked).items() if mark != before[path]
    ]
    assert (outcome.written, outcome.kept, changed) == (1, 3, [f"{WED}"])
    assert "BANKNIFTY26D0351000PE" in symbols(banked, WED)


def test_an_answer_outside_the_days_of_a_part_leaves_it_up_to_date(banked):
    window = Range(date(2026, 1, 1), WED)
    fno(banked, window=window)
    raw, later = Raw(banked, Plain()), date(2026, 12, 8)
    symbol = "NSE:BANKNIFTY26D0850000PE"
    option(raw, later, symbol, [at(later, 9, 15)], (later, later))
    _, _, read = fno(banked, window=window)
    assert [file for file in read if file.startswith("1MIN")] == []


def test_a_missing_file_is_written_again(banked):
    fno(banked)
    path_of(banked, TUE).unlink()
    outcome, _, _ = fno(banked)
    assert (outcome.written, outcome.kept) == (1, 3)
    assert path_of(banked, TUE).is_file()


def minutes_read(read):
    return [file for file in read if file.startswith("1MIN")]


def test_later_days_are_a_part_of_their_own_and_the_year_keeps_both(banked):
    fno(banked, window=Range(date(2026, 1, 1), WED))
    fno(banked, window=Range(THU, date(2026, 12, 31)))
    parts = record(banked)["parts"]
    assert [(p["from"], p["to"], p["days"]) for p in parts] == [
        ("2026-01-01", f"{WED}", [f"{MON}", f"{TUE}", f"{WED}"]),
        (f"{THU}", "2026-12-31", [f"{FRI}"]),
    ]
    outcome, _, read = fno(banked)
    assert (outcome.written, outcome.kept, minutes_read(read)) == (0, 4, [])
    outcome, _, _ = fno(banked, window=Range(THU, FRI))
    assert (outcome.written, outcome.kept) == (0, 1)


def test_a_later_answer_writes_the_days_since_and_reads_no_other(banked):
    first = Range(date(2026, 1, 1), date(2026, 12, 4))
    fno(banked, window=first)
    raw, day = Raw(banked, Plain()), date(2026, 12, 8)
    symbol = "NSE:BANKNIFTY26D0850000PE"
    option(raw, day, symbol, [at(day, 9, 15)], (date(2026, 12, 5), day))
    outcome, said, read = fno(banked)
    assert (outcome.written, outcome.kept) == (1, 4)
    assert len(minutes_read(read)) == 1
    assert [line.split(" files")[0] for line in said] == [
        "1MIN FNO NSE BANKNIFTY 2026: 4 day",
        "1MIN FNO NSE BANKNIFTY 2026 from 2026-12-05 to 2026-12-31: 1 day",
    ]


def test_more_days_asked_with_no_more_answers_read_nothing(banked):
    fno(banked, window=Range(MON, date(2026, 12, 3)))
    outcome, said, read = fno(banked, window=Range(MON, date(2026, 12, 9)))
    assert (outcome.written, outcome.kept, minutes_read(read)) == (0, 4, [])
    assert said == ["1MIN FNO NSE BANKNIFTY 2026: 4 day files were up to date"]


def test_an_answer_kept_again_writes_the_whole_of_the_part_it_was_in(banked):
    fno(banked)
    raw = Raw(banked, Plain())
    stamps = [at(day, 9, 15) for day in (MON, TUE, WED)]
    option(raw, date(2026, 11, 26), CALL, stamps)
    outcome, _, _ = fno(banked)
    assert (outcome.written, outcome.kept) == (0, 4)
    assert len(record(banked)["parts"]) == 1


def answer(rows):
    return {"s": "ok", "candles": rows}


def older_file(out, day, held, version=2):
    listed = tuple(
        Instrument(symbol, "future" if symbol.endswith("FUT") else "option", "", 0, "")
        for symbol in held
    )
    names = ("1MIN", f"{day}", "FNO", "NSE", "BANKNIFTY", "fyers")
    table = {}
    for symbol, rows in held.items():
        table[symbol] = {t: cell for t, *cell in candle_rows(answer(rows))}
    path = path_of(out, day)
    path.parent.mkdir(parents=True, exist_ok=True)
    header = CandleHeader(*names, listed, version)
    path.write_bytes(encode(header, frames_of(table, list(held)), Plain()))
    return path.read_bytes()


def row(stamp, close):
    return option_row(stamp, close)[:7]


@pytest.mark.parametrize("version", [1, 2])
def test_an_older_file_gives_way_to_one_that_holds_all_it_held(banked, version):
    older_file(banked, MON, {CALL: [row(at(MON, 9, 15), 100.0)]}, version)
    _, said, _ = fno(banked)
    header, _ = read_day(banked, MON)
    assert (header.schema_version, len(header.instruments)) == (2, 2)
    assert not [line for line in said if "older" in line]


@pytest.mark.parametrize("version", [1, 2])
def test_an_older_file_that_holds_more_stays_and_its_day_is_named(banked, version):
    held = {CALL: [row(at(MON, 9, 15), 100.0), row(at(MON, 9, 40), 100.0)]}
    before = older_file(banked, MON, held, version)
    _, said, _ = fno(banked)
    assert path_of(banked, MON).read_bytes() == before
    line = (
        f"1MIN FNO NSE BANKNIFTY 2026: {MON} keeps its older file: the new one lacks"
        f" {CALL} at 09:40"
    )
    assert line in said
    assert record(banked)["parts"][0]["older"] == {
        f"{MON}": f"the new one lacks {CALL} at 09:40"
    }
    _, again, read = fno(banked)
    assert line in again and not [f for f in read if f.startswith("1MIN")]


class Torn(Plain):
    def decompress(self, data):
        raise ValueError("unreadable zstd data")


@pytest.mark.parametrize("codec", [Plain, Torn])
def test_an_older_file_that_cannot_be_read_stays_and_its_day_is_named(banked, codec):
    path = path_of(banked, MON)
    path.parent.mkdir(parents=True)
    path.write_bytes(b"\x03\x00\x00\x00abc")
    outcome, said, _ = fno(banked, codec=codec())
    assert path.read_bytes() == b"\x03\x00\x00\x00abc"
    assert (outcome.written, outcome.kept) == (3, 1)
    assert any(f"{MON} keeps its older file: its source cannot be read" in s for s in said)


def test_an_older_file_may_lose_a_live_futures_copied_candles_and_nothing_else(banked):
    raw = Raw(banked, Plain())
    live, window = "NSE:BANKNIFTY26DECFUT", (date(2026, 9, 1), date(2026, 12, 2))
    more = {"endpoint": "history-oi", "price": 4000.0}
    future(raw, date(2026, 12, 29), live, [at(MON, 9, 15)], window, **more)
    copied = {
        CALL: [row(at(MON, 9, 15), 100.0)],
        live: [row(at(MON, 9, 15), 4000.0)],
    }
    older_file(banked, MON, copied)
    fno(banked)
    assert symbols(banked, MON) == ["BANKNIFTY26NOV50000CE", "BANKNIFTY26NOVFUT"]


def test_a_live_futures_own_candles_may_not_be_lost(banked):
    raw = Raw(banked, Plain())
    live, window = "NSE:BANKNIFTY26DECFUT", (date(2026, 9, 1), date(2026, 12, 2))
    more = {"endpoint": "history-oi", "price": 4000.0}
    future(raw, date(2026, 12, 29), live, [at(FRI, 9, 15)], window, **more)
    held = {live: [row(at(FRI, 9, 15), 4000.0), row(at(FRI, 9, 16), 4001.0)]}
    before = older_file(banked, FRI, held)
    _, said, _ = fno(banked)
    assert path_of(banked, FRI).read_bytes() == before
    assert any(f"{live} at 09:16" in line for line in said)


def test_day_files_this_writes_nothing_for_are_named_and_left(banked):
    gone = date(2026, 3, 9)
    before = older_file(banked, gone, {CALL: [row(at(gone, 9, 15), 1.0)]})
    _, said, _ = fno(banked)
    assert path_of(banked, gone).read_bytes() == before
    assert said[-1] == (
        "1MIN FNO NSE BANKNIFTY 2026: 1 day files there hold nothing this writes, "
        "2026-03-09 to 2026-03-09; they are left as they are"
    )


def test_another_folder_takes_a_whole_tree_and_its_records_and_the_root_nothing(
    banked, tmp_path
):
    same = {CALL: [row(at(TUE, 9, 15), 101.0)]}
    more = {CALL: [row(at(MON, 9, 15), 100.0), row(at(MON, 9, 40), 100.0)]}
    older_file(banked, TUE, same)
    kept = older_file(banked, MON, more)
    into = tmp_path / "staging"

    def rooted():
        paths = [p for p in banked.rglob("*") if into not in (p, *p.parents)]
        return {p: p.read_bytes() for p in paths if p.is_file()}

    before = rooted()
    fno(banked, into=into)
    assert rooted() == before
    assert day_files(into) == [
        f"1MIN/FNO/NSE/BANKNIFTY/2026/{day}.bin" for day in (MON, TUE, WED, FRI)
    ]
    assert path_of(into, MON).read_bytes() == kept
    assert record(into)["parts"][0]["days"] == [f"{d}" for d in (MON, TUE, WED, FRI)]
    outcome, _, read = fno(banked, into=into)
    assert outcome.written == 0 and not [f for f in read if f.startswith("1MIN")]


def test_a_staged_tree_renamed_into_place_is_up_to_date_there(banked, tmp_path):
    into = tmp_path / "staging"
    fno(banked, into=into)
    (into / "1MIN").rename(banked / "1MIN")
    (into / "_state" / "fno").rename(banked / "_state" / "fno")
    outcome, _, read = fno(banked)
    assert (outcome.written, outcome.kept) == (0, 4)
    assert not [file for file in read if file.startswith("1MIN")]


def crude(out):
    raw = Raw(out, Plain())
    near, far, live = date(2026, 11, 19), date(2026, 12, 18), date(2027, 1, 19)
    before, after = date(2026, 11, 18), date(2026, 12, 21)
    keep_expiries(raw, CRUDE, [date(2026, 12, 16)], (near, far))
    late = [at(before, 9, 0), at(before, 23, 54)]
    option(raw, date(2026, 12, 16), "MCX:CRUDEOIL26DEC5500.5CE", late, underlying=CRUDE)
    future(raw, far, "MCX:CRUDEOIL26DECFUT", late, underlying=CRUDE)
    future(raw, near, "MCX:CRUDEOIL26NOVFUT", late[:1], underlying=CRUDE)
    window = (date(2026, 9, 1), date(2026, 12, 22))
    more = {"endpoint": "history-oi", "underlying": CRUDE}
    stamps = [at(before, 9, 0), at(after, 9, 0)]
    future(raw, live, "MCX:CRUDEOIL27JANFUT", stamps, window, **more)
    return before, after


def test_a_commodity_has_its_day_and_its_futures_alone_beside_it(tmp_path):
    before, after = crude(tmp_path)
    outcome, _, _ = fno(tmp_path)
    place = "MCX/CRUDEOIL"
    assert day_files(tmp_path) == [
        f"1MIN/{segment}/{place}/2026/{day}.bin"
        for segment in ("FNO", "FUTURES")
        for day in (before, after)
    ]
    header, frames = read_day(tmp_path, before, place)
    assert (header.exchange, header.name) == ("MCX", "CRUDEOIL")
    option_, *_ = header.instruments
    assert (option_.strike_paise, option_.side) == (550_050, "CE")
    assert [frame.timestamp_unix_ms // 1000 for frame in frames] == [
        at(before, 9, 0),
        at(before, 23, 54),
    ]
    alone, _ = read_day(tmp_path, before, place, "FUTURES")
    assert alone.segment == "FUTURES"
    assert [item.symbol for item in alone.instruments] == [
        "MCX:CRUDEOIL26NOVFUT",
        "MCX:CRUDEOIL26DECFUT",
    ]
    assert symbols(tmp_path, after, place=place) == ["CRUDEOIL27JANFUT"]
    assert outcome.written == 4
    part = record(tmp_path, place)["parts"][0]
    assert part["days"] == part["futures"] == [f"{before}", f"{after}"]


def test_a_commoditys_missing_futures_file_is_written_again(tmp_path):
    before, _ = crude(tmp_path)
    fno(tmp_path)
    path = path_of(tmp_path, before, "MCX/CRUDEOIL", "FUTURES")
    path.unlink()
    outcome, _, _ = fno(tmp_path)
    assert (outcome.written, outcome.kept, path.is_file()) == (1, 3, True)


def test_a_commoditys_older_futures_file_that_holds_more_is_named_too(tmp_path):
    before, _ = crude(tmp_path)
    place = "MCX/CRUDEOIL"
    fno(tmp_path)
    alone = path_of(tmp_path, before, place, "FUTURES")
    alone.write_bytes(path_of(tmp_path, before, place).read_bytes())
    held = alone.read_bytes()
    path_of(tmp_path, before, place).unlink()
    _, said, _ = fno(tmp_path)
    assert alone.read_bytes() == held
    lacks = "FUTURES: the new one lacks MCX:CRUDEOIL26DEC5500.5CE"
    assert any(f"{before} keeps its older file: {lacks}" in line for line in said)


def test_no_other_exchange_gets_a_futures_file(banked):
    fno(banked)
    assert not (banked / "1MIN/FUTURES").exists()
    assert record(banked)["parts"][0]["futures"] == []
