import json
from datetime import date

from fyers_wide import MASTERS, world
from fyers_world import weekdays
from test_fyers_cli import Plain, Run
from tools.fyers.candles import (
    FLAG_PRESENT,
    FLAG_VOLUME,
    U32,
    CandleFrame,
    CandleHeader,
    Instrument,
    decode,
    encode,
    header_payload,
)
from tools.fyers.daybars import write_days
from tools.fyers.dayfile import write_bytes
from tools.fyers.ist import day_end, day_start
from tools.fyers.rawstore import Raw

NIFTY = Instrument("NSE:NIFTY50-INDEX", "index", "", 0, "")
SBIN = Instrument("NSE:SBIN-EQ", "equity", "", 0, "")
ACC = Instrument("NSE:ACC-EQ", "equity", "", 0, "")
TCS = Instrument("NSE:TCS-EQ", "equity", "", 0, "")
RELIANCE = Instrument("NSE:RELIANCE-EQ", "equity", "", 0, "")
KNOWN = FLAG_PRESENT | FLAG_VOLUME
MINUTE = 60
OPEN = 9 * 3600 + 15 * MINUTE
GREEKS = ("iv", "delta", "gamma", "theta", "vega")


def minute(day: date, n: int) -> int:
    return (day_start(day) + OPEN + n * MINUTE) * 1000


def frame(day, n, flags, opens, highs, lows, closes, volumes):
    zeros = (0,) * len(flags)
    floats = {name: (0.0,) * len(flags) for name in GREEKS}
    return CandleFrame(
        minute(day, n), n, flags, opens, highs, lows, closes, volumes, zeros, **floats
    )


def minute_header(day, segment, name, instruments):
    return CandleHeader(
        "1MIN", day.isoformat(), segment, "NSE", name, "fyers", instruments
    )


def minutes_file(out, folder, day, segment, name, instruments, frames):
    header = minute_header(day, segment, name, instruments)
    path = out / "1MIN" / folder / f"{day:%Y}" / f"{day}.bin"
    write_bytes(path, encode(header, tuple(frames), Plain()))
    return path


def nifty_day(out, day, rows):
    frames = [
        frame(day, n, (FLAG_PRESENT,), (o,), (h,), (lo,), (c,), (0,))
        for n, (o, h, lo, c) in enumerate(rows)
    ]
    return minutes_file(out, "INDEX/NSE/NIFTY", day, "INDEX", "NIFTY", (NIFTY,), frames)


def daily_answer(out, symbol, first, last, rows):
    body = {
        "s": "ok",
        "candles": [[day_start(d), o, h, lo, c, v] for d, o, h, lo, c, v in rows],
    }
    key = f"1DAY/history/{symbol}/{day_start(first)}-{day_end(last)}"
    Raw(out, Plain()).keep(key, json.dumps(body), "ok", len(rows))


def days(out, say=None, **options):
    return write_days(
        out, Raw(out, Plain()), MASTERS, Plain(), say or (lambda line: None), **options
    )


def read(path):
    return decode(path.read_bytes(), Plain())


def said():
    lines = []
    return lines, lines.append


def stamps(day_list):
    return [day_start(d) * 1000 for d in day_list]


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

    assert days(tmp_path, say).written == 2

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
    assert [f.timestamp_unix_ms for f in frames] == stamps([first, second])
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
    assert "1DAY/INDEX/NSE/NIFTY/2024.bin: 2 days, fyers 1MIN" in lines


def test_a_bar_takes_only_the_minutes_its_instrument_traded_in_time_order(tmp_path):
    day = date(2024, 3, 28)
    frames = [
        frame(day, 2, (KNOWN, KNOWN), (11, 21), (13, 22), (10, 20), (12, 21), (5, 7)),
        frame(day, 0, (KNOWN, 0), (9, 0), (10, 0), (8, 0), (9, 0), (3, 0)),
        frame(day, 1, (KNOWN, KNOWN), (9, 19), (11, 25), (9, 18), (10, 20), (4, 6)),
    ]
    minutes_file(tmp_path, "EQUITY/NSE", day, "EQUITY", "", (ACC, TCS), frames)

    days(tmp_path)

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

    days(tmp_path)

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

    days(tmp_path)

    header, frames = read(tmp_path / "1DAY/EQUITY/NSE/2024.bin")
    assert header.instruments == (ACC, TCS)
    assert [f.flags for f in frames] == [(0, KNOWN), (KNOWN, 0)]
    assert [f.close for f in frames] == [(0, 5), (9, 0)]


def test_only_the_spots_and_stocks_are_read_never_a_chain_or_futures(tmp_path):
    day = date(2024, 3, 28)
    for folder in ("CHAIN/NSE/NIFTY", "FUTURES/NSE/NIFTY", "FNO/NSE/NIFTY"):
        frames = [frame(day, 0, (KNOWN,), (9,), (10,), (8,), (9,), (3,))]
        segment = folder.split("/")[0]
        minutes_file(tmp_path, folder, day, segment, "NIFTY", (NIFTY,), frames)

    assert days(tmp_path).written == 0
    assert not (tmp_path / "1DAY").exists()


def test_a_partial_or_misnamed_minute_file_is_not_read(tmp_path):
    day = date(2024, 3, 28)
    written = nifty_day(tmp_path, day, [(10, 10, 10, 10)])
    written.rename(written.with_name(written.name + ".partial"))
    nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    (written.parent / "notes.bin").write_bytes(b"not a day")

    days(tmp_path)

    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert [f.close for f in frames] == [(20,)]


def test_an_unreadable_day_is_named_and_left_out_and_the_year_still_written(tmp_path):
    good = nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    bad = good.with_name("2024-03-28.bin")
    bad.write_bytes(b"\x01\x00")
    lines, say = said()

    days(tmp_path, say)

    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert [f.close for f in frames] == [(20,)]
    assert any(line.startswith(f"{bad}: ") and "left out" in line for line in lines)


def test_a_minute_file_holding_another_day_is_named_and_left_out(tmp_path):
    path = nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    path.rename(path.with_name("2024-03-29.bin"))
    nifty_day(tmp_path, date(2024, 3, 28), [(30, 30, 30, 30)])
    lines, say = said()

    days(tmp_path, say)

    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert [f.close for f in frames] == [(30,)]
    assert any("2024-03-29.bin" in line and "2024-03-27" in line for line in lines)


def test_a_year_file_holding_every_day_of_its_minutes_is_not_built_again(tmp_path):
    nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    days(tmp_path)
    target = tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin"
    target.write_bytes(target.read_bytes())
    before = target.stat().st_mtime_ns
    lines, say = said()

    outcome = days(tmp_path, say)

    assert (outcome.written, outcome.kept) == (0, 1)
    assert target.stat().st_mtime_ns == before
    assert lines == []


def test_a_year_file_missing_a_day_of_its_minutes_is_built_again(tmp_path):
    nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    days(tmp_path)
    nifty_day(tmp_path, date(2024, 3, 28), [(30, 30, 30, 30)])

    outcome = days(tmp_path)

    assert (outcome.written, outcome.kept) == (1, 0)
    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert [f.close for f in frames] == [(20,), (30,)]


def test_again_builds_a_year_file_that_already_holds_every_day(tmp_path):
    path = nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    days(tmp_path)
    path.unlink()
    nifty_day(tmp_path, date(2024, 3, 27), [(25, 25, 25, 25)])

    outcome = days(tmp_path, again=True)

    assert (outcome.written, outcome.kept) == (1, 0)
    _, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert [f.close for f in frames] == [(25,)]


def test_an_unreadable_year_file_is_built_again(tmp_path):
    nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    target = tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin"
    write_bytes(target, b"\x01\x00")

    outcome = days(tmp_path)

    assert (outcome.written, outcome.kept) == (1, 0)
    _, frames = read(target)
    assert [f.close for f in frames] == [(20,)]


def test_a_day_fyers_has_a_daily_candle_for_takes_it_over_the_minutes(tmp_path):
    first, second, third = date(2024, 3, 26), date(2024, 3, 27), date(2024, 3, 28)
    nifty_day(tmp_path, second, [(2200000, 2201000, 2199000, 2200500)])
    nifty_day(tmp_path, third, [(2210000, 2215000, 2208000, 2214000)])
    daily_answer(
        tmp_path,
        "NSE:NIFTY50-INDEX",
        date(2024, 1, 1),
        date(2024, 3, 26),
        [(first, 21900.5, 21950, 21850, 21930.25, 0)],
    )
    daily_answer(
        tmp_path,
        "NSE:NIFTY50-INDEX",
        date(2024, 3, 27),
        date(2024, 12, 31),
        [(third, 22100, 22150, 22080, 22120.75, 0)],
    )
    lines, say = said()

    days(tmp_path, say)

    header, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert header.source == "fyers 1D+1MIN"
    assert header.instruments == (NIFTY,)
    assert [f.timestamp_unix_ms for f in frames] == stamps([first, second, third])
    assert [f.close for f in frames] == [(2193025,), (2200500,), (2212075,)]
    assert [f.high for f in frames] == [(2195000,), (2201000,), (2215000,)]
    assert [f.flags for f in frames] == [(KNOWN,), (FLAG_PRESENT,), (KNOWN,)]
    assert "1DAY/INDEX/NSE/NIFTY/2024.bin: 3 days, fyers 1D+1MIN" in lines


def test_a_year_before_the_minutes_is_written_from_the_daily_candles(tmp_path):
    nifty_day(tmp_path, date(2024, 3, 27), [(20, 20, 20, 20)])
    old = [date(2016, 5, 2), date(2016, 5, 3)]
    rows = [(d, 7800, 7850, 7790, 7820 + n, 0) for n, d in enumerate(old)]
    first, last = date(2015, 6, 1), date(2016, 5, 31)
    daily_answer(tmp_path, "NSE:NIFTY50-INDEX", first, last, rows)

    assert days(tmp_path).written == 2

    header, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2016.bin")
    assert (header.source, header.name) == ("fyers 1D", "NIFTY")
    assert header.instruments == (NIFTY,)
    assert [f.timestamp_unix_ms for f in frames] == stamps(old)
    assert [f.close for f in frames] == [(782000,), (782100,)]
    assert not (tmp_path / "1DAY/INDEX/NSE/NIFTY/2015.bin").exists()


def test_minutes_are_read_only_for_what_the_daily_candles_lack(tmp_path):
    day = date(2024, 3, 28)
    header = minute_header(day, "INDEX", "NIFTY", (NIFTY,))
    payload = header_payload(header)
    torn = U32.pack(len(payload)) + payload + b"\x09\x00\x00"
    write_bytes(tmp_path / f"1MIN/INDEX/NSE/NIFTY/2024/{day}.bin", torn)
    everything = (date(2024, 1, 1), date(2024, 12, 31))
    nifty = [(day, 22100, 22150, 22080, 22120, 0)]
    daily_answer(tmp_path, "NSE:NIFTY50-INDEX", *everything, nifty)
    stocks = [
        frame(day, 0, (KNOWN, KNOWN), (9, 50), (10, 52), (8, 49), (9, 51), (3, 4)),
    ]
    minutes_file(tmp_path, "EQUITY/NSE", day, "EQUITY", "", (ACC, SBIN), stocks)
    sbin = [(day, 600, 610, 590, 605, 123456)]
    daily_answer(tmp_path, "NSE:SBIN-EQ", *everything, sbin)
    lines, say = said()

    days(tmp_path, say)

    assert lines == [
        "1DAY/EQUITY/NSE/2024.bin: 1 days, fyers 1D+1MIN",
        "1DAY/INDEX/NSE/NIFTY/2024.bin: 1 days, fyers 1D",
    ]
    _, (bar,) = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert bar.close == (2212000,)
    header, (bar,) = read(tmp_path / "1DAY/EQUITY/NSE/2024.bin")
    assert header.instruments == (ACC, SBIN)
    assert (bar.close, bar.volume) == ((9, 60500), (3, 123456))


def test_an_impossible_daily_bar_gives_way_to_the_minutes_or_is_left_out(tmp_path):
    held, alone, fine = date(2000, 3, 27), date(2000, 3, 28), date(2000, 3, 29)
    nifty_day(tmp_path, held, [(2200000, 2201000, 2199000, 2200500)])
    daily_answer(
        tmp_path,
        "NSE:NIFTY50-INDEX",
        date(2000, 1, 1),
        date(2000, 12, 31),
        [
            (held, 0, 0, 0, 22005, 0),
            (alone, 22100, 22150, 22120, 22110, 0),
            (fine, 22100, 22150, 22080, 22120, 0),
        ],
    )
    lines, say = said()

    days(tmp_path, say)

    header, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2000.bin")
    assert header.source == "fyers 1D+1MIN"
    assert [f.timestamp_unix_ms for f in frames] == stamps([held, fine])
    assert [f.close for f in frames] == [(2200500,), (2212000,)]
    stand_in = "is impossible; the day's minutes stand in where held"
    first = "open 0, high 0, low 0, close 2200500"
    second = "open 2210000, high 2215000, low 2212000, close 2211000"
    assert lines[:2] == [
        f"NSE:NIFTY50-INDEX 2000-03-27: FYERS' daily bar ({first} paise) {stand_in}",
        f"NSE:NIFTY50-INDEX 2000-03-28: FYERS' daily bar ({second} paise) {stand_in}",
    ]


def test_a_stock_with_an_impossible_daily_bar_is_absent_that_day(tmp_path):
    day = date(2000, 3, 27)
    everything = (date(2000, 1, 1), date(2000, 12, 31))
    daily_answer(tmp_path, "NSE:SBIN-EQ", *everything, [(day, 0, 0, 0, 10.35, 0)])
    daily_answer(tmp_path, "NSE:RELIANCE-EQ", *everything, [(day, 9, 10, 8, 9.5, 7)])

    days(tmp_path)

    header, (bar,) = read(tmp_path / "1DAY/EQUITY/NSE/2000.bin")
    assert header.instruments == (RELIANCE,)
    assert (bar.flags, bar.close) == ((KNOWN,), (950,))


def test_a_zero_low_that_agrees_with_its_open_and_close_is_kept(tmp_path):
    day = date(2000, 1, 3)
    everything = (date(2000, 1, 1), date(2000, 12, 31))
    daily_answer(
        tmp_path, "NSE:NIFTY50-INDEX", *everything, [(day, 0, 0.5, 0, 0.25, 0)]
    )

    days(tmp_path)

    _, (bar,) = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2000.bin")
    assert (bar.open, bar.high, bar.low, bar.close) == ((0,), (50,), (0,), (25,))


def test_a_year_written_from_minutes_is_built_again_when_daily_candles_arrive(
    tmp_path,
):
    day = date(2024, 3, 27)
    nifty_day(tmp_path, day, [(20, 20, 20, 20)])
    days(tmp_path)
    assert days(tmp_path).kept == 1
    everything = (date(2024, 1, 1), date(2024, 12, 31))
    daily_answer(
        tmp_path, "NSE:NIFTY50-INDEX", *everything, [(day, 0.25, 0.25, 0.25, 0.25, 0)]
    )

    outcome = days(tmp_path)

    assert (outcome.written, outcome.kept) == (1, 0)
    header, frames = read(tmp_path / "1DAY/INDEX/NSE/NIFTY/2024.bin")
    assert (header.source, [f.close for f in frames]) == ("fyers 1D", [(25,)])
    assert days(tmp_path).kept == 1


def test_the_days_command_writes_the_folders_and_years_asked_for(tmp_path):
    run = Run(tmp_path)
    run.masters()
    out = run.out
    for year in (2024, 2025):
        nifty_day(out, date(year, 3, 28), [(10, 10, 10, 10)])
    day = date(2024, 3, 28)
    sensex = [frame(day, 0, (FLAG_PRESENT,), (5,), (5,), (5,), (5,), (0,))]
    minutes_file(out, "INDEX/BSE/SENSEX", day, "INDEX", "SENSEX", (NIFTY,), sensex)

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


def test_the_days_command_again_rebuilds_held_years(tmp_path):
    run = Run(tmp_path)
    run.masters()
    nifty_day(run.out, date(2024, 3, 28), [(10, 10, 10, 10)])
    assert run("days") == 0

    assert run("days", "--again") == 0

    assert run.lines[-1] == (
        f"1 year files written under {run.out / '1DAY'};"
        " 0 already held every day of their minutes"
    )


def test_the_days_command_refuses_a_folder_that_is_not_a_spot_or_stock_one(tmp_path):
    run = Run(tmp_path)
    run.masters()
    refusal = (
        "--only names a folder under 1MIN/INDEX or 1MIN/EQUITY, such as INDEX/NSE/NIFTY"
    )

    for folder in ("../INDEX", "INDEX/../CHAIN", "CHAIN/NSE/NIFTY", "INDEX//NIFTY"):
        assert run("days", "--only", folder) == 1
    assert run.lines == [refusal] * 4


def daily_calls(wide, symbol):
    return sorted(
        (int(query["range_from"]), int(query["range_to"]))
        for _, query in wide.calls
        if query.get("symbol") == symbol and query.get("resolution") == "1D"
    )


def test_the_daily_command_asks_before_and_over_the_minutes_once(tmp_path):
    wide = world()
    run = Run(tmp_path, send=wide.send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 0
    daily = weekdays(date(2026, 6, 1), date(2026, 12, 2))
    wide.history[("NSE:NIFTY50-INDEX", "1D")] = [day_start(d) for d in daily]
    wide.calls.clear()

    assert run("daily", "--stage", "1") == 0

    assert daily_calls(wide, "NSE:NIFTY50-INDEX") == [
        (day_start(date(2024, 8, 30)), day_end(date(2025, 8, 30))),
        (day_start(date(2025, 8, 31)), day_end(date(2026, 8, 31))),
        (day_start(date(2026, 9, 1)), day_end(date(2026, 12, 2))),
    ]
    wide.calls.clear()
    assert run("daily", "--stage", "1") == 0
    assert daily_calls(wide, "NSE:NIFTY50-INDEX") == []
    assert run("days", "--only", "INDEX/NSE/NIFTY") == 0
    header, frames = read(run.out / "1DAY/INDEX/NSE/NIFTY/2026.bin")
    assert header.source == "fyers 1D"
    assert [f.timestamp_unix_ms for f in frames] == stamps(daily)
    assert {f.close for f in frames} == {(1050,)}


def test_the_daily_command_reuses_the_daily_candles_stage_five_kept(tmp_path):
    wide = world()
    run = Run(tmp_path, send=wide.send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1") == 0
    kept = (date(2025, 8, 31), date(2026, 8, 31))
    daily_answer(run.out, "NSE:NIFTY50-INDEX", *kept, [(kept[1], 1, 1, 1, 1, 0)])
    wide.calls.clear()

    assert run("daily", "--stage", "1") == 0

    assert daily_calls(wide, "NSE:NIFTY50-INDEX") == [
        (day_start(date(2024, 8, 30)), day_end(date(2025, 8, 30))),
        (day_start(date(2026, 9, 1)), day_end(date(2026, 12, 2))),
    ]
