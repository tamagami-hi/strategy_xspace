from ssp_worker.analyses import ANALYSES, FULL


def test_no_size_is_advised_from_the_trades_as_they_came():
    assert "sizing" not in ANALYSES and "sizing" not in FULL
