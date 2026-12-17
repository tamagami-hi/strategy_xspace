from datetime import date

from test_fyers_cli import Plain, Run
from tools.fyers.candles import (
    FLAG_PRESENT,
    FLAG_VOLUME,
    CandleFrame,
    CandleHeader,
    Instrument,
    decode,
    encode,
)
from tools.fyers.daybars import write_days
from tools.fyers.dayfile import write_bytes
from tools.fyers.ist import day_start

NIFTY = Instrument("NSE:NIFTY50-INDEX", "index", "", 0, "")
ACC = Instrument("NSE:ACC-EQ", "equity", "", 0, "")
TCS = Instrument("NSE:TCS-EQ", "equity", "", 0, "")
KNOWN = FLAG_PRESENT | FLAG_VOLUME
MINUTE = 60
OPEN = 9 * 3600 + 15 * MINUTE
GREEKS = {name: () for name in ("iv", "delta", "gamma", "theta", "vega")}


def minute(day: date, n: int) -> int:
    return (day_start(day) + OPEN + n * MINUTE) * 1000


def frame(day, n, flags, opens, highs, lows, closes, volumes):
    zeros = (0,) * len(flags)
    floats = {name: (0.0,) * len(flags) for name in GREEKS}
    return CandleFrame(
        minute(day, n), n, flags, opens, highs, lows, closes, volumes, zeros, **floats
    )


def minutes_file(out, folder, day, segment, name, instruments, frames):
    header = CandleHeader(
        "1MIN", day.isoformat(), segment, "NSE", name, "fyers", instruments
    )
    path = out / "1MIN" / folder / f"{day:%Y}" / f"{day}.bin"
    write_bytes(path, encode(header, tuple(frames), Plain()))
    return path


def nifty_day(out, day, rows):
    frames = [
        frame(day, n, (FLAG_PRESENT,), (o,), (h,), (lo,), (c,), (0,))
        for n, (o, h, lo, c) in enumerate(rows)
    ]
    return minutes_file(out, "INDEX/NSE/NIFTY", day, "INDEX", "NIFTY", (NIFTY,), frames)


def read(path):
    return decode(path.read_bytes(), Plain())


def said():
    lines = []
    return lines, lines.append


def test_a_year_of_index_minutes_becomes_one_file_with_a_bar_a_day(tmp_path):
    first, second, later = date(2024, 3, 27), date(2024, 3, 28), date(2025, 1, 2)
    nifty_day(tmp_path, first, [(2200000, 2201000, 2199000, 2200500)])
    nifty_day(
        tmp_path,
        second,
        [
            (2210000, 2212000, 2209500, 2211000),
            (2211000, 2215000, 2208000, 2214000),
            (2214000, 2214500, 2213000, 2213500),
        ],
    )
    nifty_day(tmp_path, later, [(2300000, 2300000, 2300000, 2300000)])
    lines, say = said()

    assert write_days(tmp_path, Plain(), say).written == 2

    header, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert (header.timeframe, header.period, header.segment) == (
        "1DAY",
        "2024",
        "INDEX",
    )
    assert (header.exchange, header.name, header.source) == (
        "NSE",
        "NIFTY",
        "fyers 1MIN",
    )
    assert header.instruments == (NIFTY,)
    assert [f.timestamp_unix_ms for f in frames] == [
        day_start(first) * 1000,
        day_start(second) * 1000,
    ]
    assert [f.sequence for f in frames] == [0, 1]
    bar = frames[1]
    assert (bar.flags, bar.open, bar.high, bar.low, bar.close) == (
        (FLAG_PRESENT,),
        (2210000,),
        (2215000,),
        (2208000,),
        (2213500,),
    )
    assert (bar.volume, bar.oi, bar.iv) == ((0,), (0,), (0.0,))
    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2025.bin")
    assert [f.close for f in frames] == [(2300000,)]
    assert "1DAY/INDEX/NSE/NIFTY/2024.bin: 2 days" in lines


def test_a_bar_takes_only_the_minutes_its_instrument_traded_in_time_order(tmp_path):
    day = date(2024, 3, 28)
    frames = [
        frame(day, 2, (KNOWN, KNOWN), (11, 21), (13, 22), (10, 20), (12, 21), (5, 7)),
        frame(day, 0, (KNOWN, 0), (9, 0), (10, 0), (8, 0), (9, 0), (3, 0)),
        frame(day, 1, (KNOWN, KNOWN), (9, 19), (11, 25), (9, 18), (10, 20), (4, 6)),
    ]
    minutes_file(tmp_path, "EQUITY/NSE", day, "EQUITY", "", (ACC, TCS), frames)

    write_days(tmp_path, Plain(), said()[1])

    header, (bar,) = read(tmp_path / "1DAY/EQUITY/NSE/2024.bin")
    assert (header.segment, header.name, header.instruments) == (
        "EQUITY",
        "",
        (ACC, TCS),
    )
    assert bar.flags == (KNOWN, KNOWN)
    assert bar.open == (9, 19)
    assert bar.high == (13, 25)
    assert bar.low == (8, 18)
    assert bar.close == (12, 21)
    assert bar.volume == (12, 13)


def test_a_day_with_a_minute_of_unknown_volume_has_no_volume(tmp_path):
    day = date(2024, 3, 28)
    frames = [
        frame(day, 0, (KNOWN,), (9,), (10,), (8,), (9,), (3,)),
        frame(day, 1, (FLAG_PRESENT,), (9,), (11,), (9,), (10,), (0,)),
    ]
    minutes_file(tmp_path, "EQUITY/NSE", day, "EQUITY", "", (ACC,), frames)

    write_days(tmp_path, Plain(), said()[1])

    _, (bar,) = read(tmp_path / "1DAY/EQUITY/NSE/2024.bin")
    assert (bar.flags, bar.volume) == ((FLAG_PRESENT,), (0,))


def test_the_year_file_lists_every_stock_of_the_year_and_marks_absent_days_empty(
    tmp_path,
):
    first, second = date(2024, 3, 27), date(2024, 3, 28)
    only_tcs = [frame(first, 0, (KNOWN,), (5,), (6,), (4,), (5,), (2,))]
    only_acc = [frame(second, 0, (KNOWN,), (9,), (10,), (8,), (9,), (3,))]
    minutes_file(tmp_path, "EQUITY/NSE", first, "EQUITY", "", (TCS,), only_tcs)
    minutes_file(tmp_path, "EQUITY/NSE", second, "EQUITY", "", (ACC,), only_acc)

    write_days(tmp_path, Plain(), said()[1])

    header, frames = read(tmp_path / "1DAY/EQUITY/NSE/2024.bin")
    assert header.instruments == (ACC, TCS)
    assert [f.flags for f in frames] == [(0, KNOWN), (KNOWN, 0)]
    assert [f.close for f in frames] == [(0, 5), (9, 0)]


def test_only_the_spots_and_stocks_are_read_never_a_chain_or_futures(tmp_path):
    day = date(2024, 3, 28)
    for folder in ("CHAIN/NSE/NIFTY", "FUTURES/NSE/NIFTY", "FNO/NSE/NIFTY"):
        frames = [frame(day, 0, (KNOWN,), (9,), (10,), (8,), (9,), (3,))]
        minutes_file(
            tmp_path, folder, day, folder.split("/")[0], "NIFTY", (NIFTY,), frames
        )

    assert write_days(tmp_path, Plain(), said()[1]).written == 0
    assert not (tmp_path / "1DAY").exists()


def test_a_partial_or_misnamed_minute_file_is_not_read(tmp_path):
    day = date(2024, 3, 28)
    written = nifty_day(tmp_path, day, [(10, 10, 10, 10)])
    written.rename(written.with_name(written.name + ".partial"))
    nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    (written.parent / "notes.bin").write_bytes(b"not a day")

    write_days(tmp_path, Plain(), said()[1])

    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert [f.close for f in frames] == [(20,)]


def test_an_unreadable_day_is_named_and_left_out_and_the_year_still_written(tmp_path):
    good = nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    bad = good.with_name("2024-03-28.bin")
    bad.write_bytes(b"\x01\x00")
    lines, say = said()

    write_days(tmp_path, Plain(), say)

    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert [f.close for f in frames] == [(20,)]
    assert any(line.startswith(f"{bad}: ") and "left out" in line for line in lines)


def test_a_minute_file_holding_another_day_is_named_and_left_out(tmp_path):
    path = nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    path.rename(path.with_name("2024-03-29.bin"))
    nifty_day(tmp_path, date(2024, 3, 28), [(30, 30, 30, 30)])
    lines, say = said()

    write_days(tmp_path, Plain(), say)

    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert [f.close for f in frames] == [(30,)]
    assert any("2024-03-29.bin" in line and "2024-03-27" in line for line in lines)


def test_the_days_command_writes_the_folders_and_years_asked_for(tmp_path):
    run = Run(tmp_path)
    out = run.out
    for year in (2024, 2025):
        nifty_day(out, date(year, 3, 28), [(10, 10, 10, 10)])
    sensex = [
        frame(date(2024, 3, 28), 0, (FLAG_PRESENT,), (5,), (5,), (5,), (5,), (0,))
    ]
    minutes_file(
        out, "INDEX/BSE/SENSEX", date(2024, 3, 28), "INDEX", "SENSEX", (NIFTY,), sensex
    )

    assert run("days", "--only", "INDEX/NSE/NIFTY", "--year", "2025") == 0

    assert sorted(p.relative_to(out).as_posix() for p in (out / "1DAY").rglob("*")) == [
        "1DAY/INDEX",
        "1DAY/INDEX/NSE",
        "1DAY/INDEX/NSE/NIFTY",
        "1DAY/INDEX/NSE/NIFTY/2025.bin",
    ]
    assert run.lines[-1] == (
        f"1 year files written under {out / '1DAY'};"
        " 0 already held every day of their minutes"
    )


def test_the_days_command_refuses_a_folder_that_is_not_a_spot_or_stock_one(tmp_path):
    run = Run(tmp_path)
    refusal = (
        "--only names a folder under 1MIN/INDEX or 1MIN/EQUITY, such as INDEX/NSE/NIFTY"
    )

    for folder in ("../INDEX", "INDEX/../CHAIN", "CHAIN/NSE/NIFTY", "INDEX//NIFTY"):
        assert run("days", "--only", folder) == 1
    assert run.lines == [refusal] * 4


def test_a_year_file_holding_every_day_of_its_minutes_is_not_built_again(tmp_path):
    nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    write_days(tmp_path, Plain(), said()[1])
    target = tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin"
    target.write_bytes(target.read_bytes())
    held = target.stat().st_mtime_ns
    lines, say = said()

    outcome = write_days(tmp_path, Plain(), say)

    assert (outcome.written, outcome.kept) == (0, 1)
    assert target.stat().st_mtime_ns == held
    assert lines == []


def test_a_year_file_missing_a_day_of_its_minutes_is_built_again(tmp_path):
    nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    write_days(tmp_path, Plain(), said()[1])
    nifty_day(tmp_path, date(2024, 3, 28), [(30, 30, 30, 30)])

    outcome = write_days(tmp_path, Plain(), said()[1])

    assert (outcome.written, outcome.kept) == (1, 0)
    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert [f.close for f in frames] == [(20,), (30,)]


def test_again_builds_a_year_file_that_already_holds_every_day(tmp_path):
    path = nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    write_days(tmp_path, Plain(), said()[1])
    path.unlink()
    nifty_day(tmp_path, date(2024, 3, 27), [(25, 25, 25, 25)])

    outcome = write_days(tmp_path, Plain(), said()[1], again=True)

    assert (outcome.written, outcome.kept) == (1, 0)
    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert [f.close for f in frames] == [(25,)]


def test_an_unreadable_year_file_is_built_again(tmp_path):
    nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    target = tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin"
    write_bytes(target, b"\x01\x00")

    outcome = write_days(tmp_path, Plain(), said()[1])

    assert (outcome.written, outcome.kept) == (1, 0)
    _, frames = read(target)
    assert [f.close for f in frames] == [(20,)]


def test_the_days_command_again_rebuilds_held_years(tmp_path):
    run = Run(tmp_path)
    nifty_day(run.out, date(2024, 3, 28), [(10, 10, 10, 10)])
    assert run("days") == 0

    assert run("days", "--again") == 0

    assert run.lines[-1] == (
        f"1 year files written under {run.out / '1DAY'};"
        " 0 already held every day of their minutes"
    )
