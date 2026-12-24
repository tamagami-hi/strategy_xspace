from collections import Counter

from tools.fyers.rawstore import Raw

GREEKS = "expired-greeks"
AGAIN = "expired-greeks-again"
REFUSED = "refused"
EXPIRED_ENDPOINTS = frozenset({"expired", GREEKS})
GREEK_NAMES = {
    "implied_volatility": "iv",
    "iv": "iv",
    "delta": "delta",
    "gamma": "gamma",
    "theta": "theta",
    "vega": "vega",
}


def series_of(key: str, endpoint: str) -> tuple[str, str] | None:
    parts = key.split("/")
    if len(parts) != 6 or parts[1] != endpoint or parts[4].endswith("FUT"):
        return None
    return f"{parts[2]}/{parts[3]}", parts[4]


def greekless(raw: Raw) -> frozenset[tuple[str, str]]:
    return frozenset(greekless_windows(raw))


def greekless_windows(raw: Raw) -> dict[tuple[str, str], int]:
    plain = Counter(series_of(e["key"], "expired") for e in raw.entries())
    plain.pop(None, None)
    for entry in raw.entries():
        plain.pop(series_of(entry["key"], GREEKS), None)
    return plain


def re_ask_windows(raw: Raw) -> int:
    return sum(greekless_windows(raw).values())
