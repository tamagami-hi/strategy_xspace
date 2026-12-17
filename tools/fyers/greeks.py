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
    keys = [entry["key"] for entry in raw.entries()]
    plain = {s for k in keys if (s := series_of(k, "expired")) is not None}
    asked = {s for k in keys if (s := series_of(k, GREEKS)) is not None}
    return frozenset(plain - asked)


def re_ask_windows(raw: Raw) -> int:
    waiting = greekless(raw)
    return sum(1 for e in raw.entries() if series_of(e["key"], "expired") in waiting)
