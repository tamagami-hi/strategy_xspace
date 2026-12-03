import json
from datetime import date

from tools.fyers.transport import Reply

TOKEN_CODES = frozenset({-8, -15, -16, -17})
RATE_CODES = frozenset({-429, -360})
UNAUTHORISED = 401
TOO_MANY = 429
REQUEST_TIMEOUT = 408
SERVER_CODES = frozenset({-99})
OK = 200
SERVER_ERROR = 500
GOOD = frozenset({"ok", "no_data"})
FIXED_COLUMNS = ("timestamp", "open", "high", "low", "close", "volume")


class FyersError(Exception):
    def __init__(self, code: int | None, message: str) -> None:
        super().__init__(f"code {code}: {message}")
        self.code = code
        self.message = message


class TokenRejected(FyersError):
    def __init__(self, code: int | None, message: str) -> None:
        super().__init__(code, message)
        self.args = (f"FYERS rejected the token (code {code}): log in again",)


class RateLimited(FyersError):
    pass


class ApiError(FyersError):
    pass


class ServerError(ApiError):
    pass


class Refusal(ApiError):
    pass


def parsed(text: str) -> dict | None:
    try:
        body = json.loads(text)
    except json.JSONDecodeError:
        return None
    return body if isinstance(body, dict) else None


def from_fyers(body: dict | None) -> bool:
    if body is None:
        return False
    code = body.get("code")
    return body.get("s") == "error" or (isinstance(code, int) and code < 0)


def answer(reply: Reply) -> dict:
    body = parsed(reply.text)
    code = body.get("code") if body else None
    message = str(body.get("message", "")) if body else reply.text[:200]
    if code in TOKEN_CODES or reply.status == UNAUTHORISED:
        raise TokenRejected(code if code is not None else reply.status, message)
    if code in RATE_CODES or reply.status == TOO_MANY:
        raise RateLimited(code if code is not None else reply.status, message)
    if body is None:
        raise ServerError(reply.status, f"the answer is not a JSON object: {message}")
    if reply.status == OK and body.get("s") in GOOD:
        return body
    lasting = reply.status >= SERVER_ERROR or reply.status == REQUEST_TIMEOUT
    lasting = lasting or code in SERVER_CODES
    if lasting or not from_fyers(body):
        raise ServerError(code if code is not None else reply.status, message)
    raise Refusal(code if code is not None else reply.status, message)


def columns(body: dict) -> tuple[str, ...]:
    named = body.get("columns")
    if named is None:
        return FIXED_COLUMNS
    if not isinstance(named, list) or "timestamp" not in named or "close" not in named:
        raise ApiError(None, "the answer's columns name no timestamp or close")
    return tuple(named)


def rows(body: dict) -> list[list]:
    candles = body.get("candles", [])
    if not isinstance(candles, list):
        raise ApiError(None, "malformed candle list")
    named = columns(body)
    width, at = len(named), named.index("timestamp")
    for row in candles:
        if not isinstance(row, list) or len(row) < width or not is_epoch(row[at]):
            raise ApiError(None, f"malformed candle {str(row)[:80]}")
    return candles


def is_epoch(value: object) -> bool:
    return isinstance(value, int) and not isinstance(value, bool) and value > 0


def candle_times(body: dict) -> list[int]:
    at = columns(body).index("timestamp")
    return [row[at] for row in rows(body)]


def candle_closes(body: dict) -> list[tuple[int, float]]:
    named = columns(body)
    at, close = named.index("timestamp"), named.index("close")
    pairs = [(row[at], row[close]) for row in rows(body)]
    return [
        (t, c)
        for t, c in pairs
        if isinstance(c, int | float) and not isinstance(c, bool)
    ]


def data_of(body: dict, part: str) -> dict:
    data = body.get("data")
    inner = data.get(part) if isinstance(data, dict) else None
    if not isinstance(inner, dict):
        raise ApiError(None, f"the answer has no data.{part}")
    return inner


def text_list(value: object, what: str) -> list[str]:
    if not isinstance(value, list) or not all(isinstance(v, str) for v in value):
        raise ApiError(None, f"the answer's {what} is not a list of text")
    return value


def expiry_lists(body: dict) -> tuple[list[date], list[date]]:
    dates = data_of(body, "expiry_dates")

    def read(name: str) -> list[date]:
        try:
            return [date.fromisoformat(v) for v in text_list(dates.get(name, []), name)]
        except ValueError:
            raise ApiError(
                None, f"an expiry date in {name} is not yyyy-mm-dd"
            ) from None

    return read("options"), read("futures")


def contract_lists(body: dict) -> tuple[list[str], list[str]]:
    contracts = data_of(body, "contracts")
    options = text_list(contracts.get("options", []), "options")
    futures = text_list(contracts.get("futures", []), "futures")
    return options, futures
