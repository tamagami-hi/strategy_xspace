import json
from datetime import date, datetime

import pytest
from fyers_chains import (
    Plain,
    keep,
    keep_contract,
    keep_expiries,
    keep_index,
    option_row,
    span,
)
from fyers_fno import (
    BANK,
    CRUDE,
    FRI,
    MON,
    NEAR,
    THU,
    TUE,
    WED,
    bank,
    fno,
    future,
    option,
)
from fyers_wide import TODAY
from fyers_world import FIXTURES, at
from tools.fyers.candles import CandleHeader, Instrument, encode
from tools.fyers.cli import main
from tools.fyers.fnorecords import Range
from tools.fyers.ist import IST, day_end, day_start
from tools.fyers.masters import NAMES
from tools.fyers.rawstore import Raw

NOW = datetime(2026, 12, 25, 1, 0, tzinfo=IST)
RUN = "python3 -m tools.fyers"
NIFTY, SBIN = "NSE:NIFTY50-INDEX", "NSE:SBIN-EQ"


def no_network(*_):
    raise AssertionError("nothing may be called")


def masters(raw):
    for name in NAMES:
        path = FIXTURES / f"master_{name}.csv"
        if path.is_file():
            raw.keep_file(f"masters/{TODAY}/{name}", ".csv", path.read_bytes())


@pytest.fixture
def out(tmp_path):
    out = tmp_path / "data"
    masters(Raw(out, Plain()))
    return out


def run(out, *argv):
    said = []
    code = main(
        ["unconverted", *argv],
        environ={"FYERS_OUT": str(out)},
        now=lambda: NOW,
        send=no_network,
        write=said.append,
        codec=Plain,
        candles=lambda level=None: Plain(),
    )
    return code, said


def touch(out, *names):
    for name in names:
        path = out / f"{name}.bin"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"")


def written_for(out, segment, days, place="NSE/BANKNIFTY"):
    touch(out, *(f"1MIN/{segment}/{place}/{day:%Y}/{day}" for day in days))


NONE = [
    "every raw answer that holds a candle is in a day file (0 answers left out by rule)"
]


def test_nothing_is_named_once_every_answer_is_in_a_day_file(out):
    raw = bank(out)
    keep_index(raw, NIFTY, MON, {at(MON, 9, 15): 25_000.0})
    empty = "NSE:BANKNIFTY26NOV51000CE"
    keep_contract(raw, BANK, NEAR, empty, (MON, NEAR), [])
    fno(out)
    touch(out, f"1MIN/INDEX/NSE/NIFTY/2026/{MON}")
    written_for(out, "FUTURES", [MON])
    assert run(out) == (0, NONE)


def test_contracts_in_no_record_are_named_by_exchange_with_the_command(out):
    raw = bank(out)
    option(raw, NEAR, "MCX:CRUDEOIL26NOV5500CE", [at(MON, 23, 54)], underlying=CRUDE)
    written_for(out, "FUTURES", [MON])
    code, said = run(out)
    assert code == 6
    assert said[0] == (
        "1MIN contracts of MCX in no FNO file: 1 answer, 1 candle, 2026-11-02 to "
        "2026-11-26"
    )
    assert said[1] == (f"  {RUN} fno --exchange MCX --from 2026-11-02 --to 2026-11-26")
    assert said[2] == (
        f"  1MIN/expired-greeks/{CRUDE}/{NEAR}/MCX:CRUDEOIL26NOV5500CE/"
        f"{span(date(2026, 11, 2), NEAR)}"
    )
    assert said[3].startswith("1MIN contracts of NSE in no FNO file: 3 answers, 8 ")
    assert said[-1] == "4 raw answers still need a day file"


def test_an_answer_kept_after_the_files_were_written_is_named_alone(out):
    bank(out)
    written_for(out, "FUTURES", [MON])
    fno(out)
    late = "NSE:BANKNIFTY26NOV52000CE"
    option(Raw(out, Plain()), NEAR, late, [at(MON, 9, 15)])
    code, said = run(out)
    assert code == 6
    assert said[0].startswith("1MIN contracts of NSE in no FNO file: 1 answer, 1 ")
    assert late in said[2]


@pytest.mark.parametrize("window", [(date(2026, 1, 1), WED), (TUE, date(2026, 12, 31))])
def test_an_answer_the_files_reach_only_in_part_is_named(out, window):
    bank(out)
    written_for(out, "FUTURES", [MON])
    fno(out, window=Range(*window))
    code, said = run(out)
    assert code == 6
    assert said[0].startswith("1MIN contracts of NSE in no FNO file: 3 answers")


def test_an_answer_the_writer_could_not_read_is_named_apart(out):
    raw = bank(out)
    written_for(out, "FUTURES", [MON])
    key = next(e["key"] for e in raw.entries() if "50000CE" in e["key"])
    raw.keep(key, json.dumps({"s": "ok", "candles": [[1, 2]]}), "ok", 1)
    fno(out)
    code, said = run(out)
    assert code == 6
    assert said[0].startswith("answers the writer could not read: 1 answer, 1 candle")
    assert said[1] == f"  {key}"


def test_a_day_that_keeps_its_older_file_is_named(out):
    bank(out)
    written_for(out, "FUTURES", [MON])
    fno(out)
    path = out / "_state/fno/NSE/BANKNIFTY/2026.json"
    record = json.loads(path.read_text())
    record["parts"][0]["older"] = {f"{MON}": "the new one lacks NSE:X at 09:40"}
    path.write_text(json.dumps(record))
    code, said = run(out)
    assert code == 6
    assert said[0] == (
        f"1MIN FNO NSE/BANKNIFTY {MON} keeps its older file: the new one lacks NSE:X "
        "at 09:40"
    )


def test_a_staging_folder_counts_beside_the_root(out, tmp_path):
    bank(out)
    into = tmp_path / "staging"
    fno(out, into=into)
    written_for(into, "FUTURES", [MON])
    assert run(out)[0] == 6
    assert run(out, "--into", str(into)) == (0, NONE)


def test_a_future_and_a_chain_of_a_stock_that_left_have_a_command_of_their_own(out):
    raw = Raw(out, Plain())
    acc, day = "NSE:ACC-EQ", date(2022, 5, 26)
    keep_expiries(raw, acc, [day], (day,))
    window = (date(2022, 5, 2), day)
    morning = [at(date(2022, 5, 4), 9, 15)]
    option(raw, day, "NSE:ACC22MAY2000CE", morning, window, acc)
    future(raw, day, "NSE:ACC22MAYFUT", morning, window, acc)
    keep_index(raw, acc, date(2022, 5, 4), {morning[0]: 2000.0})
    (out / "_state/left-fno.txt").write_text(f"{acc} {day} {day}\n")
    equity_file(out, date(2022, 5, 4), [acc])
    fno(out, window=Range(date(2022, 1, 1), date(2022, 12, 31)))
    code, said = run(out)
    dates = "--from 2022-05-02 --to 2022-05-26"
    assert code == 6
    assert [line for line in said if RUN in line] == [
        f"  {RUN} frames --stage 8 {dates}",
        f"  {RUN} frames --stage 8 {dates}",
    ]
    assert said[0].startswith("1MIN futures of stocks that left F&O in no FUTURES")
    assert said[3].startswith("1MIN options of stocks that left F&O in no CHAIN")
    place = "NSE/ACC"
    days = [date(2022, 5, 4)]
    written_for(out, "FUTURES", days, place)
    written_for(out, "CHAIN", days, place)
    assert run(out)[0] == 0


def test_an_option_is_missed_from_the_chain_only_while_its_expiry_is_the_nearest(out):
    raw = bank(out)
    keep_index(raw, BANK, MON, {at(MON, 9, 15): 50_000.0})
    written_for(out, "INDEX", [MON, FRI])
    written_for(out, "FUTURES", [MON])
    written_for(out, "CHAIN", [MON, TUE])
    fno(out)
    code, said = run(out)
    assert code == 6
    assert said[0].startswith("1MIN options in no CHAIN file: 1 answer, 2 candles")
    assert said[2].count("26D0350000PE") == 1
    written_for(out, "CHAIN", [FRI])
    assert run(out)[0] == 0


def live(raw, window, stamps):
    more = {"endpoint": "history-oi", "price": 4000.0}
    expiry = date(2026, 12, 29)
    future(raw, expiry, "NSE:BANKNIFTY26DECFUT", stamps, window, **more)


def test_a_live_futures_answer_of_other_contracts_alone_is_missed_from_no_file(out):
    raw = bank(out)
    written_for(out, "FUTURES", [MON])
    live(raw, (date(2026, 9, 1), date(2026, 12, 2)), [at(FRI, 9, 15)])
    live(raw, (date(2026, 5, 24), date(2026, 8, 31)), [at(date(2026, 8, 3), 9, 15)])
    fno(out)
    assert run(out) == (0, [NONE[0].replace("0 answers", "1 answer")])
    live(raw, (date(2026, 12, 3), date(2026, 12, 24)), [at(date(2026, 12, 4), 9, 15)])
    fno(out)
    code, said = run(out)
    assert code == 6
    assert said[0].startswith("1MIN futures in no FUTURES file: 1 answer, 1 candle")


def test_a_window_that_begins_before_fyers_serves_contracts_needs_no_file_of_then(out):
    raw, first, expiry = Raw(out, Plain()), date(2018, 10, 10), date(2018, 10, 25)
    window = (date(2018, 7, 18), expiry)
    symbol = "NSE:ACC18OCT1400CE"
    option(raw, expiry, symbol, [at(first, 9, 15)], window, "NSE:ACC-EQ")
    live = {"endpoint": "history-oi", "underlying": CRUDE}
    copied = [at(date(2018, 8, 1), 9, 0)]
    old = (date(2018, 6, 28), date(2018, 10, 5))
    future(raw, date(2027, 1, 19), "MCX:CRUDEOIL27JANFUT", copied, old, **live)
    code, said = run(out)
    assert code == 6
    assert [line for line in said if RUN in line] == [
        f"  {RUN} fno --exchange NSE --from 2018-10-10 --to 2018-10-25"
    ]
    fno(out, only="NSE:ACC-EQ", window=Range(first, date(2026, 12, 24)))
    assert run(out)[0] == 0


@pytest.mark.parametrize(
    ("stamps", "found"),
    [
        ([at(THU, 11, 0)], 0),
        ([at(THU, 9, 15)], 6),
        ([at(WED, 11, 0), at(THU, 11, 0)], 6),
    ],
)
def test_an_expiry_no_strike_of_which_had_traded_by_an_open_has_no_chain_to_miss(
    out, stamps, found
):
    raw = Raw(out, Plain())
    keep_index(raw, BANK, WED, {at(WED, 9, 15): 50_000.0})
    written_for(out, "INDEX", [WED, THU])
    option(raw, NEAR, "NSE:BANKNIFTY26NOV50000CE", stamps, (WED, NEAR))
    fno(out)
    code, said = run(out)
    assert code == found
    if not found:
        assert said == [NONE[0].replace("0 answers", "1 answer")]


def test_a_chain_waits_for_the_days_spot_to_have_a_file(out):
    raw = Raw(out, Plain())
    keep_index(raw, BANK, MON, {at(MON, 9, 15): 50_000.0})
    option(raw, NEAR, "NSE:BANKNIFTY26NOV50000CE", [at(MON, 9, 15)])
    fno(out)
    code, said = run(out)
    assert code == 6
    assert [line for line in said if RUN not in line and not line.startswith(" ")] == [
        f"1MIN indices in no INDEX file: 1 answer, 1 candle, {MON} to {MON}",
        "1 raw answer still needs a day file",
    ]


def test_an_underlying_without_a_spot_is_not_missed_from_the_chain(out):
    raw = Raw(out, Plain())
    option(
        raw,
        NEAR,
        "BSE:RELIANCE26NOV1500CE",
        [at(MON, 9, 15)],
        underlying="BSE:RELIANCE-A",
    )
    fno(out)
    assert run(out)[0] == 0


def test_a_stock_with_no_cash_candle_of_its_own_is_not_missed_from_the_chain(out):
    raw = Raw(out, Plain())
    symbol = "NSE:ACC26NOV1500CE"
    option(raw, NEAR, symbol, [at(MON, 9, 15)], underlying="NSE:ACC-EQ")
    equity_file(out, MON, [SBIN])
    fno(out)
    assert run(out)[0] == 0


def test_spots_and_cash_are_looked_for_by_their_own_folders(out):
    raw = Raw(out, Plain())
    keep_index(raw, NIFTY, MON, {at(MON, 9, 15): 25_000.0})
    keep_index(raw, SBIN, MON, {at(MON, 9, 15): 800.0})
    code, said = run(out)
    dates = f"--from {MON} --to {MON}"
    assert code == 6
    assert [line for line in said if RUN in line] == [
        f"  {RUN} frames --stage 3 {dates}",
        f"  {RUN} frames --stage 1 --stage 2 {dates}",
    ]
    touch(out, f"1MIN/INDEX/NSE/NIFTY/2026/{MON}", f"1MIN/EQUITY/NSE/2026/{MON}")
    assert run(out)[0] == 0


def equity_file(out, day, symbols):
    listed = tuple(Instrument(symbol, "equity", "", 0, "") for symbol in symbols)
    header = CandleHeader("1MIN", f"{day}", "EQUITY", "NSE", "", "fyers", listed)
    path = out / f"1MIN/EQUITY/NSE/{day:%Y}/{day}.bin"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(encode(header, (), Plain()))


def test_a_stock_listed_after_the_run_date_must_be_in_the_file_itself(out):
    raw = Raw(out, Plain())
    keep_index(raw, "NSE:NEWCO-EQ", MON, {at(MON, 9, 15): 100.0})
    equity_file(out, MON, [SBIN])
    code, said = run(out)
    assert code == 6
    assert said[0].startswith("1MIN cash in no EQUITY file: 1 answer")
    equity_file(out, MON, ["NSE:NEWCO-EQ", SBIN])
    assert run(out)[0] == 0


def coarse(raw, step, symbol, stamps, until):
    key = f"{step}/history/{symbol}/{day_start(date(2017, 11, 20))}-{until}"
    keep(raw, key, {"s": "ok", "candles": [[t, 1, 1, 1, 1, 5] for t in stamps]})


def test_a_coarser_candle_that_runs_into_the_finer_ones_is_left_out_by_rule(out):
    raw = Raw(out, Plain())
    first = at(date(2017, 12, 7), 9, 16)
    coarse(raw, "3MIN", NIFTY, [at(date(2017, 12, 7), 9, 15)], first - 1)
    assert run(out) == (0, [NONE[0].replace("0 answers", "1 answer")])
    coarse(raw, "10MIN", SBIN, [at(date(2017, 12, 4), 9, 15)], first - 1)
    code, said = run(out)
    assert code == 6 and len(said) == 4
    assert said[1] == (
        f"  {RUN} frames --stage 3 --step 10MIN --from 2017-11-20 --to 2017-12-07"
    )
    touch(out, "10MIN/EQUITY/NSE/2017/2017-12-04")
    assert run(out)[0] == 0


def test_days_and_months_are_looked_for_by_year(out):
    raw = Raw(out, Plain())
    year = f"{day_start(date(2016, 1, 1))}-{day_end(date(2016, 12, 31))}"
    bar = {"s": "ok", "candles": [[day_start(date(2016, 3, 1)), 1, 1, 1, 1, 5]]}
    keep(raw, f"1DAY/history/{NIFTY}/{year}", bar)
    keep(raw, f"1MONTH/history/{SBIN}/{year}", bar)
    row = option_row(day_start(date(2016, 3, 1)), 9.0)[:7]
    gone = f"1DAY/expired/{BANK}/2016-12-29/NSE:BANKNIFTY16DECFUT/{year}"
    keep(raw, gone, {"s": "ok", "candles": [row]})
    code, said = run(out)
    assert code == 6
    assert [line.split(":")[0] for line in said if line.startswith("1")] == [
        "1DAY futures in no FUTURES file",
        "1DAY indices in no INDEX file",
        "1MONTH cash in no EQUITY file",
    ]
    touch(
        out,
        "1DAY/INDEX/NSE/NIFTY/2016",
        "1MONTH/EQUITY/NSE/2016",
        "1DAY/FUTURES/NSE/BANKNIFTY/2016",
    )
    assert run(out)[0] == 0


def test_a_live_futures_coarser_candles_are_other_contracts_and_left_out(out):
    raw = Raw(out, Plain())
    window = f"{day_start(date(2016, 1, 1))}-{day_end(date(2016, 12, 31))}"
    rows = [option_row(day_start(date(2016, 3, n)), 9.0)[:7] for n in (1, 2)]
    live = f"1DAY/history-oi/{BANK}/2026-12-29/NSE:BANKNIFTY26DECFUT/{window}"
    keep(raw, live, {"s": "ok", "candles": rows})
    assert run(out) == (0, [NONE[0].replace("0 answers", "1 answer")])


def test_every_missing_answer_can_be_saved_in_a_file(out, tmp_path):
    bank(out)
    keys = tmp_path / "keys.txt"
    run(out, "--list", str(keys))
    lines = keys.read_text().splitlines()
    assert len(lines) == len(set(lines)) == 4
    assert all("\t1MIN/" in line for line in lines)


def test_a_folder_that_is_not_there_is_refused(out, tmp_path):
    code, said = run(out, "--into", str(tmp_path / "nowhere"))
    assert code == 1 and said == [f"{tmp_path / 'nowhere'} is not a folder"]
