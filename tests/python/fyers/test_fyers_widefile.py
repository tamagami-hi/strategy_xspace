from datetime import date

import pytest
from fyers_chains import Plain, option_row
from fyers_world import at
from tools.fyers.candles import (
    CandleError,
    CandleHeader,
    Instrument,
    decode,
    encode,
    read_header,
    records,
)
from tools.fyers.columns import columns_of
from tools.fyers.daycells import Piece
from tools.fyers.dayfile import frames_of
from tools.fyers.kept import candle_rows
from tools.fyers.widefile import grid_of, lost_from, opened, wide_body

DAY = date(2026, 11, 24)
SYMBOLS = ("NSE:NIFTY26N2425000CE", "NSE:NIFTY26N2425050CE", "NSE:NIFTY26NOVFUT")
STAMPS = [at(DAY, 9, 15) + 60 * n for n in range(12)]


def header(symbols=SYMBOLS, version=2):
    listed = tuple(Instrument(s, "option", "2026-11-24", 100, "CE") for s in symbols)
    names = ("1MIN", f"{DAY}", "FNO", "NSE", "NIFTY", "fyers")
    return CandleHeader(*names, listed, version)


def answer(rows):
    names = ["timestamp", "open", "high", "low", "close", "volume", "open_interest"]
    names += ["implied_volatility", "delta", "gamma", "theta", "vega"]
    return {"s": "ok", "columns": names[: len(rows[0])], "candles": rows}


def answers():
    return [
        answer([option_row(t, 100.0 + n) for n, t in enumerate(STAMPS)]),
        answer([option_row(STAMPS[n], 50.0 + n)[:7] for n in (0, 1, 2, 3, 4, 5, 9)]),
        answer([option_row(STAMPS[n], 7.0) for n in (3, 11)]),
    ]


def pieces(found, order=None):
    return [
        Piece(n, order[n] if order else n, c.stamps, c.cells)
        for n, c in enumerate(map(columns_of, found))
    ]


def by_rows(names, found):
    table = {}
    for symbol, body in zip(names.instruments, found, strict=True):
        held = table.setdefault(symbol.symbol, {})
        for stamp, *cell in candle_rows(body):
            held.setdefault(stamp, cell)
    order = [item.symbol for item in names.instruments]
    return encode(names, frames_of(table, order), Plain())


def test_a_day_is_the_same_bytes_as_the_writer_of_the_other_day_files_gives():
    names = header()
    body = wide_body(names, grid_of(3, pieces(answers())))
    assert body == by_rows(names, answers())
    _, frames = decode(body, Plain())
    assert len(frames) == 12 and frames[4].flags == (255, 7, 0)


def test_where_two_answers_hold_a_minute_the_one_kept_first_is_written():
    late = answer([option_row(t, 200.0) for t in STAMPS[:3]])
    early = answer([option_row(t, 100.0) for t in STAMPS[2:5]])
    both = [
        Piece(0, 9, *vars(columns_of(late)).values()),
        Piece(0, 4, *vars(columns_of(early)).values()),
    ]
    grid = grid_of(1, both)
    assert grid.stamps == STAMPS[:5]
    assert grid.cells[4].tolist() == [20_000, 20_000, 10_000, 10_000, 10_000]


def old(found, version=2, names=SYMBOLS):
    return by_rows(header(names[: len(found)], version), found)


def lost(older, found, excused=frozenset(), names=SYMBOLS):
    new = header(names[: len(found)])
    return lost_from(opened(older), new, grid_of(len(found), pieces(found)), excused)


@pytest.mark.parametrize("version", [1, 2])
def test_a_day_that_holds_every_value_of_the_older_file_loses_nothing(version):
    older = answers()[1:2] if version == 1 else answers()[:2]
    names = SYMBOLS[1:2] if version == 1 else SYMBOLS
    assert read_header(records(old(older, version, names))[0]).schema_version == version
    assert lost(old(older, version, names), answers()) is None


def changed(which, change):
    found = answers()
    rows = [list(row) for row in found[which]["candles"]]
    found[which] = found[which] | {"candles": change(rows)}
    return found


def nudge(rows):
    rows[4][4] += 0.05
    return rows


def forget(rows):
    rows[2][6] = None
    return rows


@pytest.mark.parametrize(
    ("found", "why"),
    [
        (answers()[:2], "NSE:NIFTY26NOVFUT"),
        (changed(0, lambda rows: rows[:-1]), "NSE:NIFTY26N2425000CE at 09:26"),
        (changed(0, nudge), "NSE:NIFTY26N2425000CE at 09:19"),
        (changed(1, forget), "NSE:NIFTY26N2425050CE at 09:17"),
        (changed(1, lambda rows: rows[:-1]), "NSE:NIFTY26N2425050CE at 09:24"),
    ],
)
def test_the_first_value_a_new_day_would_lose_is_named(found, why):
    assert lost(old(answers()), found) == why


def test_a_minute_no_instrument_of_the_new_day_has_is_a_loss():
    found = [changed(0, lambda rows: rows[:6])[0], answers()[1]]
    assert lost(old(answers()[:2]), found) == "NSE:NIFTY26N2425000CE at 09:21"


def test_a_volume_known_to_be_nothing_and_now_unknown_is_a_loss():
    quiet, dark = option_row(STAMPS[0], 7.0)[:7], option_row(STAMPS[0], 7.0)[:7]
    quiet[5], dark[5] = 0, None
    assert lost(old([answer([quiet])]), [answer([dark])]) == (
        "NSE:NIFTY26N2425000CE at 09:15"
    )


def test_an_instrument_left_out_on_purpose_is_no_loss():
    excused = frozenset({"NSE:NIFTY26NOVFUT"})
    assert lost(old(answers()), answers()[:2], excused) is None


def test_an_older_file_that_is_no_candles_file_is_refused():
    with pytest.raises(CandleError):
        opened(b"\x03\x00\x00\x00abc")
