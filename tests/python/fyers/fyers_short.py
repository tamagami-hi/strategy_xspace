import json
from datetime import date, datetime, timedelta

from fyers_wide import world
from fyers_world import minutes, weekdays
from test_fyers_cli import Plain, Run
from tools.fyers.ist import IST
from tools.fyers.rawstore import Raw

SBIN, TCS = "NSE:SBIN-EQ", "NSE:TCS-EQ"
JUL, AUG, SEP = date(2026, 7, 28), date(2026, 8, 25), date(2026, 9, 29)
OCT, NOV = date(2026, 10, 27), date(2026, 11, 23)
MONTHS = (JUL, AUG, SEP, OCT, NOV)
STRIKES = (700, 710, 720, 730, 740, 750)
EVENING = datetime(2026, 12, 25, 22, 0, tzinfo=IST)
EXPIRED = "/data/history/fno/expired/historical-data"
CONTRACTS = "/data/history/fno/expired/underlying-symbols"
HELD = 2


def names(stock: str, expiry: date) -> tuple[str, list[str]]:
    root = f"{stock.rsplit('-', 1)[0]}{expiry:%y%b}".upper()
    return f"{root}FUT", [f"{root}{k}{side}" for k in STRIKES for side in ("CE", "PE")]


def whole(stock: str, expiry: date) -> dict:
    future, options = names(stock, expiry)
    return {"options": options, "futures": [future]}


def short(stock: str, expiry: date) -> dict:
    return {"options": names(stock, expiry)[1][:HELD], "futures": []}


def new_in(stock: str, expiry: date = OCT) -> list[str]:
    future, options = names(stock, expiry)
    return [future, *options[HELD:]]


def keep_list(raw: Raw, stock: str, expiry: date, lists: dict, kind="contracts"):
    body = {"code": 200, "data": {"contracts": lists}, "message": "", "s": "ok"}
    count = len(lists["options"]) + len(lists["futures"])
    raw.keep(f"lists/{kind}/{stock}/{expiry}", json.dumps(body), "ok", count)


def fyers(october=whole):
    wide = world()
    days = [str(day) for day in MONTHS]
    wide.expiries[SBIN] = {"options": days, "futures": days}
    for stock in (SBIN, TCS):
        for day in MONTHS:
            lists = october(stock, day) if day == OCT else whole(stock, day)
            wide.contracts[(stock, str(day))] = lists
            life = minutes(weekdays(day - timedelta(days=4), day))
            for symbol in (*lists["options"], *lists["futures"]):
                wide.expired[(symbol, "1")] = life
    return wide


def downloaded(tmp_path) -> Run:
    run = Run(tmp_path, send=fyers(short).send)
    run.token()
    run.masters()
    assert run("download", "--stage", "1", "--stage", "4") == 0, run.text
    raw = Raw(run.out, Plain())
    for day in MONTHS:
        lists = short(TCS, day) if day == OCT else whole(TCS, day)
        keep_list(raw, TCS, day, lists)
    run.now = EVENING
    run.token(issued=EVENING)
    return run


def again(run: Run, wide, *argv, code: int = 0):
    run.send = wide.send
    run.lines.clear()
    assert run("lists-again", *argv) == code, run.text
    return wide


def lists_asked(wide) -> list[tuple[str, str]]:
    return [(q["symbol"], q["expiry_date"]) for p, q in wide.calls if p == CONTRACTS]


def candles_asked(wide) -> list[str]:
    return [q["symbol"] for p, q in wide.calls if p == EXPIRED]


def files_of(run: Run) -> dict[str, bytes]:
    found = (p for p in run.out.rglob("*") if p.is_file())
    return {p.relative_to(run.out).as_posix(): p.read_bytes() for p in found}
