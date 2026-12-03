from ssp_worker.report import item
from ssp_worker.series import PAISE_PER_RUPEE

NAME = "margin"
KNOWN_PEAK = f"{NAME}.peak_margin_known_days"
KNOWN_SHARE = f"{NAME}.peak_margin_share_of_capital_known_days"
KNOWN_RETURN = f"{NAME}.return_on_peak_margin_known_days"
KNOWN = (KNOWN_PEAK, KNOWN_SHARE, KNOWN_RETURN)
NAMED_AT_MOST = 10
NO_KNOWN_DAY = "no held day has a margin"
NO_MARGIN = "no margin was blocked on a held day"
NEEDS_CAPITAL = "capital"
NEEDS_NET = "every day's net P&L"
UNITS = {KNOWN_PEAK: "₹", KNOWN_SHARE: "ratio", KNOWN_RETURN: "ratio"}
METHOD = {
    KNOWN_PEAK: "the highest margin of the held days whose margin is known (ANA-32)",
    KNOWN_SHARE: "that peak over the run's capital (ANA-32)",
    KNOWN_RETURN: "the view's whole net P&L, every day's, over that peak, added up, "
    "never compounded (ANA-32)",
}


def left_out_of(held) -> list[str]:
    return [row["date"].isoformat() for row in held.rows if row["m_t"] is None]


def days_of(known: int, held: int, left_out: list[str]) -> str:
    named = ", ".join(left_out[:NAMED_AT_MOST])
    more = len(left_out) - NAMED_AT_MOST
    rest = f" and {more} more" if more > 0 else ""
    return f"{known} of {held} held days, leaving out {named}{rest}"


def gain_reading(days: str) -> str:
    return (
        f"the view's whole net P&L over the peak margin of {days}; the days left out "
        "could only raise the peak, so the true gain is nearer zero"
    )


def has_capital(capital) -> bool:
    return capital is not None and capital > 0


def known_item(key: str, value, known: int, params: dict, needs=None) -> dict:
    return item(value, known, UNITS[key], METHOD[key], params, needs=needs)


def gain_item(held, peak: int, known: int, said: dict) -> dict:
    if not held.returns_known:
        return known_item(KNOWN_RETURN, None, known, said, NEEDS_NET)
    if peak == 0:
        return known_item(KNOWN_RETURN, None, known, said | {"reason": NO_MARGIN})
    return known_item(KNOWN_RETURN, sum(held.net.values()) / peak, known, said)


def share_item(capital, peak: int, known: int, said: dict) -> dict:
    if not has_capital(capital):
        return known_item(KNOWN_SHARE, None, known, said, NEEDS_CAPITAL)
    return known_item(KNOWN_SHARE, peak / capital, known, said)


def known_items(held, params: dict) -> dict:
    if held.complete:
        return {}
    known, size = len(held.known), len(held.rows)
    left_out = left_out_of(held)
    days = {"held_days": size, "left_out": left_out}
    if not known:
        none = params | days | {"reason": NO_KNOWN_DAY}
        return {key: known_item(key, None, 0, none) for key in KNOWN}
    over = days_of(known, size, left_out)
    said = params | days | {"reading": f"over {over}"}
    gained = params | days | {"reading": gain_reading(over)}
    peak = max(row["m_t"] for row in held.known)
    capital = held.view.record["capital_paise"]
    return {
        KNOWN_PEAK: known_item(KNOWN_PEAK, peak / PAISE_PER_RUPEE, known, said),
        KNOWN_SHARE: share_item(capital, peak, known, said),
        KNOWN_RETURN: gain_item(held, peak, known, gained),
    }
