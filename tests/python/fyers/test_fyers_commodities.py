import json
from datetime import date, datetime, timedelta

import pytest
from fyers_wide import TODAY, Wide
from fyers_world import FIXTURES, at, minutes, weekdays
from test_fyers_cli import Plain, Run
from tools.fyers.commodities import commodities
from tools.fyers.ist import IST, day_start, ist_day
from tools.fyers.masters import NAMES, parse
from tools.fyers.rawstore import Raw
from tools.fyers.universe import exchange_of, is_symbol

EXPIRED = "/data/history/fno/expired/historical-data"
EXPIRIES = "/data/history/fno/expired/expiry-dates"
CONTRACTS = "/data/history/fno/expired/underlying-symbols"
HISTORY = "/data/history"
CRUDE, PETAL = "MCX:CRUDEOIL27JANFUT", "MCX:GOLDPETAL26DECFUT"
LIVE_OPTION = "MCX:CRUDEOIL27JAN9150CE"
OLD, NEWER = "MCX:CRUDEOIL18NOVFUT", "MCX:CRUDEOIL26DECFUT"
GONE_OPTION = "MCX:CRUDEOIL26DEC8400PE"
EVENING = datetime(2026, 12, 23, 20, 0, tzinfo=IST)
YESTERDAY = date(2026, 12, 22)
TONIGHT = EVENING.date()
FUTURES, OPTIONS = "6", "7"


def traded(first, last):
    days = weekdays(first, last)
    return minutes(days) + [at(day, 23, 54) for day in days]


def market(until=TONIGHT):
    wide = Wide()
    wide.expiries[CRUDE] = {
        "options": ["2026-12-16"],
        "futures": ["2018-11-19", "2026-12-18"],
    }
    wide.contracts.update(
        {
            (CRUDE, "2018-11-19"): {"futures": [OLD], "options": []},
            (CRUDE, "2026-12-16"): {"futures": [], "options": [GONE_OPTION]},
            (CRUDE, "2026-12-18"): {"futures": [NEWER], "options": []},
        }
    )
    wide.expired.update(
        {
            (OLD, "1"): traded(date(2018, 10, 11), date(2018, 11, 19)),
            (NEWER, "1"): traded(date(2026, 7, 1), date(2026, 12, 18)),
            (GONE_OPTION, "1"): traded(date(2026, 11, 2), date(2026, 12, 16)),
        }
    )
    wide.history.update(
        {
            (CRUDE, "1"): traded(date(2026, 8, 3), until),
            (LIVE_OPTION, "1"): traded(date(2026, 12, 1), until),
            (PETAL, "1"): traded(date(2026, 10, 1), until),
        }
    )
    return wide


def ready(tmp_path, now=EVENING):
    run = Run(tmp_path, now=now)
    run.token(issued=now)
    first_downloaded(run)
    run.masters()
    listed(run, now.date())
    return run


def first_downloaded(run):
    state = run.out / "_state"
    state.mkdir(parents=True)
    (state / "run.json").write_text(json.dumps({"date": TODAY.isoformat()}))


def listed(run, day, names=NAMES):
    raw = Raw(run.out, Plain())
    for name in names:
        data = (FIXTURES / f"master_{name}.csv").read_bytes()
        raw.keep_file(f"masters/{day}/{name}", ".csv", data)


def topped(run, wide, *argv):
    run.send = wide.send
    run.lines.clear()
    assert run("topup", *argv) == 0, run.text
    return wide


def asked(wide, path, symbol):
    return [
        (ist_day(int(q["range_from"])), ist_day(int(q["range_to"])))
        for p, q in wide.calls
        if p == path and q.get("symbol") == symbol
    ]


def candle_calls(wide):
    return [q["symbol"] for p, q in wide.calls if p in (HISTORY, EXPIRED)]


def test_the_commodities_are_the_mcx_lists_own_each_named_to_fyers_by_a_live_future():
    text = (FIXTURES / "master_MCX_COM.csv").read_text()
    found = commodities({"MCX_COM": parse(text)}, date(2026, 12, 23))
    assert [(c.name, c.asked_as) for c in found] == [
        ("MCX:CRUDEOIL", CRUDE),
        ("MCX:GOLDPETAL", PETAL),
    ]
    kinds = {c.symbol: c.kind for c in found[0].contracts}
    assert kinds[CRUDE] == "future" and kinds[LIVE_OPTION] == "option"
    assert is_symbol(LIVE_OPTION) and exchange_of(CRUDE) == "MCX"


def test_a_future_expiring_today_does_not_name_its_commodity():
    text = (FIXTURES / "master_MCX_COM.csv").read_text()
    crude = commodities({"MCX_COM": parse(text)}, date(2027, 1, 19))[0]
    assert crude.asked_as == "MCX:CRUDEOIL27FEBFUT"


def test_expired_futures_are_asked_since_october_2018_back_to_their_first_candle(
    tmp_path,
):
    wide = topped(ready(tmp_path), market(), "--stage", FUTURES)
    firsts = [q["range_from"] for p, q in wide.calls if p == EXPIRIES]
    assert min(firsts) == "2018-10-11"
    windows = asked(wide, EXPIRED, NEWER)
    assert windows[0] == (date(2026, 9, 10), date(2026, 12, 18))
    assert windows[-1][0] <= date(2026, 7, 1)
    assert asked(wide, EXPIRED, OLD)[0][1] == date(2018, 11, 19)


def test_the_newest_expiry_is_asked_first(tmp_path):
    wide = market()
    run = ready(tmp_path)
    topped(run, wide, "--stage", FUTURES, "--workers", "1")
    order = [q["symbol"] for p, q in wide.calls if p == EXPIRED]
    assert order.index(NEWER) < order.index(OLD)


def test_futures_and_options_are_stages_of_their_own_and_no_greeks_are_asked(tmp_path):
    run = ready(tmp_path)
    futures = topped(run, market(), "--stage", FUTURES)
    assert not {LIVE_OPTION, GONE_OPTION} & set(candle_calls(futures))
    options = topped(run, market(), "--stage", OPTIONS)
    assert {LIVE_OPTION, GONE_OPTION} <= set(candle_calls(options))
    assert not {CRUDE, PETAL, OLD, NEWER} & set(candle_calls(options))
    assert not any("include_greeks" in q for _, q in options.calls)
    assert all(q["include_oi"] == "1" for p, q in options.calls if p == EXPIRED)


def test_a_live_contract_is_asked_to_yesterday_for_mcx_trades_until_midnight(tmp_path):
    wide = topped(ready(tmp_path), market(), "--stage", FUTURES)
    windows = asked(wide, HISTORY, CRUDE)
    assert windows[0][1] == YESTERDAY
    assert windows[-1][0] <= date(2026, 8, 3)


def test_a_second_run_asks_no_candle_again(tmp_path):
    run = ready(tmp_path)
    topped(run, market(), "--stage", FUTURES, "--stage", OPTIONS)
    again = topped(run, market(), "--stage", FUTURES, "--stage", OPTIONS)
    assert candle_calls(again) == []


def test_the_next_day_adds_only_that_day_to_the_live_contracts(tmp_path):
    run = ready(tmp_path)
    topped(run, market(), "--stage", FUTURES)
    run.now = EVENING + timedelta(days=1)
    run.token(issued=run.now)
    listed(run, run.now.date())
    wide = topped(run, market(run.now.date()), "--stage", FUTURES)
    assert asked(wide, HISTORY, CRUDE) == [(date(2026, 12, 23), date(2026, 12, 23))]
    assert asked(wide, EXPIRED, NEWER) == [] and asked(wide, EXPIRED, OLD) == []


def test_a_contract_that_was_live_is_asked_whole_once_it_has_expired(tmp_path):
    run = ready(tmp_path)
    topped(run, market(), "--stage", FUTURES)
    run.now = datetime(2027, 1, 4, 20, 0, tzinfo=IST)
    run.token(issued=run.now)
    listed(run, run.now.date())
    wide = market(run.now.date())
    wide.expiries[CRUDE]["futures"].append("2026-12-31")
    wide.contracts[(CRUDE, "2026-12-31")] = {"futures": [PETAL], "options": []}
    wide.expired[(PETAL, "1")] = traded(date(2026, 10, 1), date(2026, 12, 31))
    topped(run, wide, "--stage", FUTURES)
    windows = asked(wide, EXPIRED, PETAL)
    assert windows[0][1] == date(2026, 12, 31)
    assert windows[-1][0] <= date(2026, 10, 1)


def test_a_walk_cut_short_is_walked_to_its_first_candle_on_the_next_run(tmp_path):
    run = ready(tmp_path)
    cut = market()
    older = day_start(date(2026, 9, 14)) - 1
    whole = cut.send

    def dies(method, url, headers, body):
        if CRUDE.replace(":", "%3A") in url and f"range_to={older}" in url:
            raise KeyboardInterrupt
        return whole(method, url, headers, body)

    run.send = dies
    with pytest.raises(KeyboardInterrupt):
        run("topup", "--stage", FUTURES, "--workers", "1")
    assert asked(cut, HISTORY, CRUDE) == [(date(2026, 9, 14), YESTERDAY)]
    wide = topped(run, market(), "--stage", FUTURES)
    assert asked(wide, HISTORY, CRUDE)[-1][0] <= date(2026, 8, 3)


def test_the_last_day_can_be_named_so_a_round_resumes_where_it_was(tmp_path):
    run = ready(tmp_path)
    wide = topped(run, market(), "--stage", FUTURES, "--to", "2026-12-18")
    assert asked(wide, HISTORY, CRUDE)[0][1] == date(2026, 12, 18)
    assert run("topup", "--stage", "1", "--to", "2026-12-02") == 1
    assert "--to" in run.text


def test_a_commodity_fyers_will_not_list_is_named_and_the_others_go_on(tmp_path):
    run = ready(tmp_path)
    wide = market()
    wide.expiries.pop(CRUDE)
    topped(run, wide, "--stage", FUTURES)
    assert "MCX:CRUDEOIL: FYERS listed no expired contracts" in run.text
    assert {CRUDE, PETAL} <= set(candle_calls(wide))


def test_without_the_mcx_list_the_stage_is_refused(tmp_path):
    run = Run(tmp_path, now=EVENING)
    run.token(issued=EVENING)
    first_downloaded(run)
    others = [name for name in NAMES if name != "MCX_COM"]
    listed(run, TODAY, others)
    listed(run, EVENING.date(), others)
    assert run("topup", "--stage", FUTURES) == 1
    assert "python -m tools.fyers masters" in run.text


def test_a_dry_run_names_the_stage_and_calls_nothing(tmp_path):
    run = ready(tmp_path)
    assert run("topup", "--stage", FUTURES, "--dry-run") == 0
    assert "MCX futures: 3 live contracts" in run.text
    assert "Nothing was called" in run.text


def test_the_index_day_files_hold_no_commodity(tmp_path):
    run = ready(tmp_path)
    topped(run, market(), "--stage", FUTURES)
    day = str(YESTERDAY)
    assert run("frames", "--from", day, "--to", day) == 0
    assert "0 day files" in run.text
