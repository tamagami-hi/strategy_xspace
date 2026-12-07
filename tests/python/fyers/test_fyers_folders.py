import json
from datetime import date

import pytest
from fyers_wide import MASTERS
from fyers_world import FIXTURES
from tools.fyers.candles import CandleError
from tools.fyers.frames import groups, write_frames
from tools.fyers.ladder import STEPS
from tools.fyers.masters import EQUITY, FUTIDX, FUTSTK, INDEX, Listing, Master
from tools.fyers.rawstore import Raw

REAL = json.loads((FIXTURES / "stage_names_2026-12-03.json").read_text())["stages"]
ON_DISK = json.loads((FIXTURES / "folders_on_disk.json").read_text())
EVERY_STAGE = (1, 2, 3, 4)
BAR_6 = {"FNO": "CHAIN"}


class Plain:
    suffix = ""

    def compress(self, data):
        return data

    def decompress(self, data):
        return data


def listing(token, kind, symbol, name, underlying_token=""):
    return Listing(token, kind, None, symbol, name, None, "XX", underlying_token)


def masters_of(indices, stocks, index_roots, stock_roots):
    cash = [listing(f"c{n}", INDEX, s, name) for n, (s, name) in enumerate(indices)]
    cash += [listing(f"e{n}", EQUITY, s, name) for n, (s, name) in enumerate(stocks)]
    token = {item.symbol: item.token for item in cash}
    fno = [
        listing(f"f{n}", kind, f"{symbol}FUT", root, token[symbol])
        for n, (kind, symbol, root) in enumerate(
            [(FUTIDX, s, r) for s, r in index_roots]
            + [(FUTSTK, s, r) for s, r in stock_roots]
        )
    ]
    return {"NSE_CM": Master(tuple(cash), 0), "NSE_FO": Master(tuple(fno), 0)}


def real_masters():
    indices = REAL["1"]["index"] + REAL["2"]["index"]
    roots = REAL["1"]["fno"] + REAL["2"]["fno"]
    return masters_of(indices, REAL["4"]["fno"], roots, REAL["4"]["fno"])


def test_every_real_group_of_every_stage_has_a_folder_of_its_own():
    found = groups(real_masters(), EVERY_STAGE)
    named = [g for g in found if g.segment != "EQUITY"]
    assert len(named) == 3 + 197 + 2 + 7 + 232
    places = {(g.segment, g.exchange, g.folder) for g in named}
    assert len(places) == len(named)
    day = date(2026, 12, 2)
    for group in named:
        group.path(FIXTURES, STEPS[0], day, ".zst")


def test_every_folder_already_on_beonedge_keeps_its_name_nifty_and_sensex_f_o_as_chains():
    found = groups(real_masters(), EVERY_STAGE)
    for place, names in ON_DISK.items():
        _, segment, exchange = place.split("/")
        segment = BAR_6.get(segment, segment)
        held = {
            g.folder: g.name
            for g in found
            if (g.segment, g.exchange) == (segment, exchange)
        }
        assert {name: held.get(name) for name in names} == {n: n for n in names}


def test_only_names_with_unsafe_characters_change_folder():
    found = groups(real_masters(), EVERY_STAGE)
    changed = {g.name: g.folder for g in found if g.folder != g.name}
    stock = {g.name: g.folder for g in found if g.underlying in dict(REAL["4"]["fno"])}
    assert {n: f for n, f in stock.items() if n != f} == {
        "M&M": "M_M",
        "GVT&D": "GVT_D",
    }
    assert stock["BAJAJ-AUTO"] == "BAJAJ-AUTO" and stock["NAM-INDIA"] == "NAM-INDIA"
    assert changed["SME IPO"] == "SME_IPO"
    assert changed["NIFTY 200"] == "NIFTY_200"
    assert len(changed) == 109 + 2
    assert all(" " in n for n in changed if "&" not in n)


def stage_2_run(masters, tmp_path):
    day = date(2026, 10, 14)
    raw = Raw(tmp_path, Plain())
    write_frames(
        raw, tmp_path, masters, (2,), STEPS[0], day, day, Plain(), lambda line: None
    )


@pytest.mark.parametrize(
    ("indices", "stocks", "place"),
    [
        (
            [["NSE:NIFTY50-INDEX", "NIFTY"], ["NSE:NIFTYOTHER-INDEX", "NIFTY"]],
            [],
            "INDEX/NSE/NIFTY",
        ),
        (
            [["NSE:NIFTY50-INDEX", "NIFTY"]],
            [["NSE:M&M-EQ", "M&M"], ["NSE:M_M-EQ", "M_M"]],
            "CHAIN/NSE/M_M",
        ),
    ],
)
def test_a_folder_shared_in_any_stage_refuses_a_run_of_another(
    indices, stocks, place, tmp_path
):
    masters = {**MASTERS, **masters_of(indices, stocks, [], stocks)}
    with pytest.raises(CandleError, match=place):
        stage_2_run(masters, tmp_path)
    assert not (tmp_path / "1MIN").exists()
