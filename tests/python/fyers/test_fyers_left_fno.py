import json
from datetime import date, datetime, timedelta

import pytest
from fyers_wide import TODAY, Wide, world
from fyers_world import FIXTURES, minutes, reply, weekdays
from test_fyers_cli import Plain, Run
from tools.fyers import left_fno
from tools.fyers.client import RETRIES
from tools.fyers.ist import IST, ist_day
from tools.fyers.masters import NAMES, parse
from tools.fyers.rawstore import Raw
from tools.fyers.transport import Reply

EXPIRED = "/data/history/fno/expired/historical-data"
EXPIRIES = "/data/history/fno/expired/expiry-dates"
CONTRACTS = "/data/history/fno/expired/underlying-symbols"
HISTORY = "/data/history"
NIFTY = "NSE:NIFTY50-INDEX"
ACC, IDBI, IGL = "NSE:ACC-EQ", "NSE:IDBI-EQ", "NSE:IGL-EQ"
RELIANCE, SBIN = "NSE:RELIANCE-EQ", "NSE:SBIN-EQ"
WITHOUT = [ACC, IDBI, IGL, RELIANCE]
ACC_18, ACC_22 = "NSE:ACC18OCTFUT", "NSE:ACC22JUNFUT"
IGL_21, IGL_25 = "NSE:IGL21DECFUT", "NSE:IGL25OCTFUT"
FUTURES = [ACC_18, IGL_21, ACC_22, IGL_25]
OPTIONS = [
    "NSE:ACC18OCT1500CE",
    "NSE:IGL21DEC500PE",
    "NSE:ACC22JUN2100CE",
    "NSE:IGL25OCT210CE",
]
DAYS = {
    ACC: ["2018-10-25", "2022-06-30"],
    IGL: ["2021-12-30", "2025-10-28"],
}
LISTED = {
    (ACC, "2018-10-25"): (ACC_18, OPTIONS[0]),
    (IGL, "2021-12-30"): (IGL_21, OPTIONS[1]),
    (ACC, "2022-06-30"): (ACC_22, OPTIONS[2]),
    (IGL, "2025-10-28"): (IGL_25, OPTIONS[3]),
}
EVENING = datetime(2026, 12, 24, 22, 0, tzinfo=IST)
LATER = datetime(2026, 12, 26, 22, 0, tzinfo=IST)
WINDOWS = 9
STAGE = ("--stage", "8")
NO_SYMBOL = {"s": "error", "code": -50, "message": "Invalid input"}


def row(token, name):
    parts = [f"1010000000{token}", f"{name} LTD", "0", "1", "0.05", "INE", "", ""]
    parts += ["", f"NSE:{name}-EQ", "10", "10", token, name, token, "0", "XX", ""]
    return ",".join(parts)


def cash_list():
    held = (FIXTURES / "master_NSE_CM.csv").read_text().rstrip("\n")
    rows = [row("22", "ACC"), row("1476", "IDBI"), row("11262", "IGL")]
    return "\n".join([held, *rows]) + "\n"


def listed(run, day):
    raw = Raw(run.out, Plain())
    for name in NAMES:
        data = (FIXTURES / f"master_{name}.csv").read_bytes()
        if name == "NSE_CM":
            data = cash_list().encode()
        raw.keep_file(f"masters/{day}/{name}", ".csv", data)


def market():
    wide = Wide()
    wide.expiries = {
        name: {"options": list(days), "futures": list(days)}
        for name, days in DAYS.items()
    }
    for (name, day), (future, option) in LISTED.items():
        wide.contracts[(name, day)] = {"futures": [future], "options": [option]}
        expiry = date.fromisoformat(day)
        life = minutes(weekdays(expiry - timedelta(days=9), expiry))
        wide.expired.update({(future, "1"): life, (option, "1"): life})
    return wide


def on(run, now):
    run.now = now
    run.token(issued=now)
    listed(run, now.date())


def ready(tmp_path, now=EVENING):
    run = Run(tmp_path, now=now)
    run.send = world().send
    run.token(issued=now)
    listed(run, TODAY)
    state = run.out / "_state"
    state.mkdir(parents=True)
    (state / "run.json").write_text(json.dumps({"date": TODAY.isoformat()}))
    assert run("download", "--stage", "1") == 0, run.text
    on(run, now)
    return run


def topped(run, wide, *argv):
    run.send = wide.send
    run.lines.clear()
    assert run("topup", *STAGE, *argv) == 0, run.text
    return wide


def spans(wide, symbol):
    return [
        (q["range_from"], q["range_to"])
        for p, q in wide.calls
        if p == EXPIRIES and q["symbol"] == symbol
    ]


def candles(wide):
    return [q["symbol"] for p, q in wide.calls if p == EXPIRED]


def test_the_stocks_asked_are_those_out_of_f_and_o_at_the_run_date_or_today():
    masters = {
        name: parse((FIXTURES / f"master_{name}.csv").read_text()) for name in NAMES
    }
    masters["NSE_CM"] = parse(cash_list())
    none = {**masters, "NSE_FO": parse("")}
    assert left_fno.out_of_fno(masters, masters) == WITHOUT
    assert left_fno.out_of_fno(none, masters) == [*WITHOUT, SBIN]
    assert left_fno.out_of_fno(masters, none) == [*WITHOUT, SBIN]


def test_every_such_stock_is_asked_its_expiries_from_october_2018_to_yesterday(
    tmp_path,
):
    wide = topped(ready(tmp_path), market())
    assert spans(wide, SBIN) == []
    for name in WITHOUT:
        asked = sorted(spans(wide, name))
        assert len(asked) == WINDOWS
        assert asked[0] == ("2018-10-10", "2019-10-10")
        assert asked[-1][1] == "2026-12-23"
        ends = [date.fromisoformat(last) for _, last in asked[:-1]]
        starts = [date.fromisoformat(first) for first, _ in asked[1:]]
        assert starts == [end + timedelta(days=1) for end in ends]


def test_the_stocks_found_are_written_with_their_first_and_last_expiry(tmp_path):
    run = ready(tmp_path)
    topped(run, market())
    assert (run.out / "_state" / "left-fno.txt").read_text() == (
        "NSE:ACC-EQ 2018-10-25 2022-06-30\nNSE:IGL-EQ 2021-12-30 2025-10-28\n"
    )
    assert "2 of 4 stocks had F&O" in run.text


@pytest.mark.parametrize("at_once", [1, 5_000])
def test_every_future_comes_before_any_option_and_the_oldest_expiry_first(
    tmp_path, monkeypatch, at_once
):
    monkeypatch.setattr(left_fno, "JOBS_AT_ONCE", at_once)
    wide = topped(ready(tmp_path), market(), "--workers", "1")
    assert list(dict.fromkeys(candles(wide))) == FUTURES + OPTIONS


def test_a_contract_is_asked_back_from_its_expiry_and_only_options_with_greeks(
    tmp_path,
):
    wide = topped(ready(tmp_path), market())
    for path, query in wide.calls:
        if path != EXPIRED:
            continue
        assert query["include_oi"] == "1"
        assert ("include_greeks" in query) == (query["symbol"] in OPTIONS)
    ends = {
        q["symbol"]: ist_day(int(q["range_to"])) for p, q in wide.calls if p == EXPIRED
    }
    assert ends[ACC_22] == date(2022, 6, 30) and ends[OPTIONS[3]] == date(2025, 10, 28)
    assert not [q for p, q in wide.calls if p == HISTORY]


def test_the_answers_and_the_coverage_are_kept_as_the_download_keeps_them(tmp_path):
    run = ready(tmp_path)
    topped(run, market())
    place = "NSE_ACC-EQ/2022-06-30"
    raw, coverage = run.out / "_raw", run.out / "_coverage"
    assert list((raw / "1MIN/expired" / place / "NSE_ACC22JUNFUT").iterdir())
    assert list((raw / "1MIN/expired-greeks" / place / "NSE_ACC22JUN2100CE").iterdir())
    assert (raw / f"lists/contracts/{place}.json").is_file()
    future = json.loads(
        (coverage / "future" / place / "NSE_ACC22JUNFUT.json").read_text()
    )
    assert [s["stopped"] for s in future["steps"]] == ["started"]
    option = coverage / "option" / place / "NSE_ACC22JUN2100CE.json"
    assert json.loads(option.read_text())["endpoint"] == "expired-greeks"


def test_a_second_run_asks_nothing(tmp_path):
    run = ready(tmp_path)
    topped(run, market())
    assert topped(run, market()).calls == []


def test_a_run_on_a_later_day_asks_no_list_and_no_candle_again(tmp_path):
    run = ready(tmp_path)
    topped(run, market())
    on(run, LATER)
    assert topped(run, market()).calls == []
    assert "2 of 4 stocks had F&O" in run.text


def test_an_old_answer_does_not_stand_for_a_stock_that_may_have_come_back(tmp_path):
    run = ready(tmp_path)
    topped(run, market())
    on(run, EVENING + timedelta(days=40))
    wide = topped(run, market())
    assert spans(wide, ACC) == [("2026-10-16", "2027-02-01")]


def test_a_search_cut_short_goes_on_where_it_was_on_a_later_day(tmp_path):
    run = ready(tmp_path)
    cut = market()

    def dies(method, url, headers, body):
        if "IGL" in url:
            raise KeyboardInterrupt
        return cut.send(method, url, headers, body)

    run.send = dies
    with pytest.raises(KeyboardInterrupt):
        run("topup", *STAGE, "--workers", "1")
    assert len(spans(cut, ACC)) == len(spans(cut, IDBI)) == WINDOWS
    on(run, LATER)
    wide = topped(run, market())
    assert spans(wide, ACC) == spans(wide, IDBI) == []
    assert len(spans(wide, IGL)) == WINDOWS
    assert set(candles(wide)) == {*FUTURES, *OPTIONS}


def test_a_symbol_refused_at_both_ends_is_passed_over_and_the_others_go_on(tmp_path):
    run = ready(tmp_path)
    wide = market()
    wide.refuse[IDBI] = NO_SYMBOL
    topped(run, wide)
    assert spans(wide, IDBI) == [
        ("2026-10-16", "2026-12-23"),
        ("2018-10-10", "2019-10-10"),
    ]
    assert "1 refused" in run.text
    assert set(candles(wide)) == {*FUTURES, *OPTIONS}
    errors = (run.out / "_state" / "errors.jsonl").read_text()
    assert "lists/expiries/NSE:IDBI-EQ/" in errors


def refusing(wide, symbol, code, day):
    def send(method, url, headers, body) -> Reply:
        got = wide.send(method, url, headers, body)
        path, query = wide.calls[-1]
        asked = query.get("range_from"), query.get("expiry_date")
        if path != EXPIRED and query["symbol"] == symbol and day in asked:
            return reply({"s": "error", "code": code, "message": "no"}, 400)
        return got

    return send


def test_one_refused_window_does_not_hide_a_stock_and_is_asked_again(tmp_path):
    run = ready(tmp_path)
    wide = market()
    run.send = refusing(wide, ACC, -50, "2018-10-10")
    assert run("topup", *STAGE) == 0, run.text
    assert len(spans(wide, ACC)) == WINDOWS
    assert ACC_22 in candles(wide) and ACC_18 not in candles(wide)
    again = topped(run, market())
    assert spans(again, ACC) == [("2018-10-10", "2019-10-10")]
    assert set(candles(again)) == {ACC_18, OPTIONS[0]}


def test_a_contract_list_that_fails_is_asked_once_a_run_and_the_rest_go_on(tmp_path):
    run = ready(tmp_path)
    wide = market()
    run.send = refusing(wide, ACC, -99, "2022-06-30")
    assert run("topup", *STAGE) == 0, run.text
    lists = [q["expiry_date"] for p, q in wide.calls if p == CONTRACTS]
    assert lists.count("2022-06-30") == 1 + RETRIES
    assert set(candles(wide)) == {*FUTURES, *OPTIONS} - {ACC_22, OPTIONS[2]}
    assert set(candles(topped(run, market()))) == {ACC_22, OPTIONS[2]}


def test_the_gap_check_reads_the_download_s_own_index_days_and_asks_none(tmp_path):
    run = ready(tmp_path)
    wide = market()
    for name in (ACC, IGL):
        wide.expiries.pop(name)
    expiry = date(2026, 11, 24)
    late = "NSE:ACC26NOVFUT"
    wide.expiries[ACC] = {"options": [], "futures": [str(expiry)]}
    wide.contracts[(ACC, str(expiry))] = {"options": [], "futures": [late]}
    days = weekdays(date(2026, 11, 2), expiry, frozenset({date(2026, 11, 10)}))
    wide.expired[(late, "1")] = minutes(days)
    topped(run, wide)
    assert not [q for p, q in wide.calls if q["symbol"] == NIFTY]
    logged = (run.out / "_state" / "gaps.jsonl").read_text().splitlines()
    gap = next(e for e in map(json.loads, logged) if e["symbol"] == late)
    assert gap["missing_days"] == ["2026-11-10"]


def test_the_last_day_named_leaves_out_the_expiries_after_it(tmp_path):
    run = ready(tmp_path)
    wide = market()
    wide.expiries[ACC]["futures"].append("2026-12-15")
    wide.contracts[(ACC, "2026-12-15")] = {"futures": ["NSE:ACC26DECFUT"]}
    topped(run, wide, "--to", "2026-12-10")
    assert "NSE:ACC26DECFUT" not in candles(wide)
    assert spans(wide, ACC)[0][1] == "2026-12-23"


def dry(run):
    run.send = Run.no_network
    run.lines.clear()
    assert run("topup", *STAGE, "--dry-run") == 0, run.text
    return run.text


def test_a_dry_run_counts_what_is_left_and_needs_no_token(tmp_path):
    run = ready(tmp_path)
    (run.home / "token.json").unlink()
    text = dry(run)
    assert "4 NSE stocks out of F&O on 2026-12-03 or 2026-12-24" in text
    assert "at most 36 expiry lists left" in text
    assert "Nothing was called" in text

    run.token(issued=run.now)
    lists_only = market()
    lists_only.contracts.clear()
    lists_only.blocked[ACC] = Reply(401, json.dumps({"s": "error", "code": -16}))
    run.send = lists_only.send
    assert run("topup", *STAGE, "--workers", "1") == 3
    text = dry(run)
    assert "at most 36 expiry lists left" in text


def test_a_dry_run_counts_the_contracts_not_held_once_their_lists_are(tmp_path):
    run = ready(tmp_path)
    cut = market()

    def dies(method, url, headers, body):
        if "21DEC" in url:
            raise KeyboardInterrupt
        return cut.send(method, url, headers, body)

    run.send = dies
    with pytest.raises(KeyboardInterrupt):
        run("topup", *STAGE, "--workers", "1")
    (run.home / "token.json").unlink()
    text = dry(run)
    assert "at most 0 expiry lists left" in text
    assert "2 stocks found" in text
    assert "0 contract lists, 3 futures and 4 options left, 7 requests" in text

    run.token(issued=run.now)
    topped(run, market())
    assert "0 contract lists, 0 futures and 0 options left" in dry(run)
