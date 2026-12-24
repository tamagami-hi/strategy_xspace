from datetime import date

import pytest
from tools.fyers.fnorecords import Range, without


def span(first, last):
    return Range(date(2026, 11, first), date(2026, 11, last))


@pytest.mark.parametrize(
    ("held", "lacking"),
    [
        ([], [span(10, 20)]),
        ([span(1, 30)], []),
        ([span(10, 14)], [span(15, 20)]),
        ([span(15, 25)], [span(10, 14)]),
        ([span(16, 17), span(12, 13)], [span(10, 11), span(14, 15), span(18, 20)]),
        ([span(1, 12), span(11, 15)], [span(16, 20)]),
        ([span(12, 18), span(13, 14)], [span(10, 11), span(19, 20)]),
        ([span(1, 5), span(25, 30)], [span(10, 20)]),
    ],
)
def test_the_days_no_part_has_are_what_is_left_of_the_asked_ones(held, lacking):
    assert without(span(10, 20), held) == lacking
