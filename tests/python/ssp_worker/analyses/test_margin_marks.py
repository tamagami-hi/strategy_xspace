import re
from pathlib import Path

from margin_rows import (
    FIRST,
    FIRST_DAY,
    SECOND,
    UNREAD,
    computed,
    reading,
)

from ssp_worker.analyses.margin import (
    DAYS,
    FIGURES,
    FILES,
    HELD,
    ITEMS,
    PEAK,
    PLAIN,
    STACK,
    UNKNOWN,
)
from ssp_worker.report import figure_spec

REASONS = Path(__file__).resolve().parents[4] / "crates/ssp-core/src/margin/unknown.rs"


NSE_LABEL = "exchange margin, latest published parameters, no broker add-ons"
BSE_LABEL = f"{NSE_LABEL}; NSE Clearing's figure for a BSE index"


def test_a_bse_index_s_margin_is_labelled_nse_clearing_s_on_every_figure():
    out = computed(underlying="SENSEX", exchange="BSE")
    assert out.items[PEAK]["value"] == 165_000.0
    labels = {out.items[name]["params"]["label"] for name in FIGURES}
    assert labels == {BSE_LABEL}
    note = figure_spec(out.figures[STACK])["layout"]["title"]["subtitle"]["text"]
    assert note.startswith(f"E{BSE_LABEL[1:]}. Not in it: ")


def test_an_nse_index_s_margin_says_nothing_of_another_exchange():
    out = computed()
    labels = {out.items[name]["params"]["label"] for name in FIGURES}
    assert labels == {NSE_LABEL}
    note = figure_spec(out.figures[STACK])["layout"]["title"]["subtitle"]["text"]
    assert note.startswith(f"E{NSE_LABEL[1:]}. Not in it: ")


def test_an_unread_bse_index_says_the_one_reason_once_and_draws_nothing():
    unread = UNREAD | {"unknown_detail": "no SPAN file was in force for SENSEX"}
    rows = [unread, unread | {"date": FIRST_DAY}]
    out = computed(rows, underlying="SENSEX", exchange="BSE", files=[])
    assert reading(out.items[UNKNOWN]) == "2 with no SPAN file in force"
    said = [reading(out.items[name]) for name in ITEMS if name != UNKNOWN]
    assert said == [None] * (len(ITEMS) - 1)
    assert out.figures == {}
    assert out.tables[DAYS].num_rows == 2
    assert out.tables[FILES].num_rows == 0


def test_a_day_with_two_reasons_counts_under_each():
    both = UNREAD | {"unknown_reason": "contract_missing, no_elm"}
    found = computed([FIRST, both]).items[UNKNOWN]
    assert found["value"] == 1
    assert reading(found) == (
        "1 with a held contract that is not in its file, 1 with no exposure margin rate"
    )


def test_every_reason_the_engine_writes_is_said_in_words():
    codes = re.findall(r'=> "([a-z_]+)"', REASONS.read_text())
    assert len(codes) == 9
    assert sorted(codes) == sorted(PLAIN)
    for code in codes:
        found = computed([FIRST, UNREAD | {"unknown_reason": code}]).items[UNKNOWN]
        assert "_" not in reading(found)


def test_the_stand_in_and_the_floor_are_said_on_the_day_and_in_the_items():
    row = FIRST | {"prior_eod": True, "excludes": "delivery_margin"}
    out = computed([row, SECOND], kept=3)
    stood_in = (
        "the previous session's end-of-day file stood in until the day's first file"
    )
    notes = [row["note"] for row in out.tables[DAYS].to_pylist()]
    assert notes == [f"{stood_in}; a floor: the delivery margin is not in it", ""]
    held = reading(out.items[HELD])
    assert held.startswith("2 of the view's 3 kept days held a position")
    assert held.endswith(f"on 1 of them {stood_in}")
    assert reading(out.items[PEAK]) == (
        "reached on 2026-11-05 at 11:06:00; "
        "a floor on 1 of the days, which leave out delivery margin"
    )


def test_a_day_stored_only_in_part_stays_known_and_says_so():
    out = computed([FIRST | {"partial": True}, SECOND])
    notes = [row["note"] for row in out.tables[DAYS].to_pylist()]
    assert notes == ["the files were stored only in part", ""]
    assert reading(out.items[HELD]) == (
        "on 1 of them the files were stored only in part"
    )
    assert out.items[PEAK]["value"] == 165_000.0
    assert out.items[UNKNOWN]["value"] == 0


def test_an_unreadable_day_is_said_in_words_and_never_as_no_file():
    detail = "2026-11-05 could not be read: permission denied"
    row = UNREAD | {"unknown_reason": "unreadable", "unknown_detail": detail}
    out = computed([FIRST, row])
    assert reading(out.items[UNKNOWN]) == "1 whose SPAN files could not be read"
    assert out.tables[DAYS].to_pylist()[1]["note"] == f"unknown: {detail}"


def test_a_carried_long_option_s_premium_is_said_to_count_on_the_day_it_was_paid():
    said = "a long option was carried, whose premium counts only on the day it was paid"
    out = computed([FIRST, SECOND | {"carries_long_option": True}])
    notes = [row["note"] for row in out.tables[DAYS].to_pylist()]
    assert notes == ["", said]
    assert reading(out.items[HELD]) == f"on 1 of them {said}"
    assert "Q-71" in out.items[PEAK]["params"]["open_questions"]
    null = computed([UNREAD | {"date": FIRST_DAY, "carries_long_option": True}, SECOND])
    assert reading(null.items[HELD]) == f"on 1 of them {said}"


def test_every_note_of_the_days_held_is_said_in_one_reading():
    row = FIRST | {"prior_eod": True, "partial": True, "carries_long_option": True}
    found = reading(computed([row, SECOND], kept=3).items[HELD]).split("; ")
    assert found[0] == "2 of the view's 3 kept days held a position"
    assert [part.split(" them ")[0] for part in found[2:]] == ["on 1 of"] * 3


def test_a_held_day_whose_market_data_is_lost_is_counted_and_shows_neither_figure():
    one = computed(days_lost=1)
    assert reading(one.items[HELD]) == (
        "1 more held day has no market data, so neither its P&L nor its margin is shown"
    )
    assert (one.items[HELD]["value"], one.items[UNKNOWN]["value"]) == (2, 0)
    assert one.items[PEAK]["value"] == 165_000.0
    two = reading(computed(days_lost=2, kept=3).items[HELD])
    assert two.startswith("2 of the view's 3 kept days held a position")
    assert two.endswith(
        "2 more held days have no market data, "
        "so neither their P&L nor their margin is shown"
    )


def test_a_view_whose_every_held_day_is_lost_says_so():
    out = computed([], days_lost=1)
    assert out.items[PEAK]["value"] is None
    assert "1 more held day has no market data" in reading(out.items[HELD])
