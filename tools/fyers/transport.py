import gzip
import http.client
import urllib.error
import urllib.request
import zlib
from dataclasses import dataclass
from urllib.parse import urlsplit

TIMEOUT_SECONDS = 60
USER_AGENT = "strategyspace-fyers/1 (Mozilla/5.0 compatible)"
GZIP = "gzip"


@dataclass(frozen=True)
class Reply:
    status: int
    text: str


class NetworkError(Exception):
    pass


def received(request: urllib.request.Request) -> tuple[int, str | None, bytes]:
    try:
        with urllib.request.urlopen(request, timeout=TIMEOUT_SECONDS) as answer:
            return answer.status, answer.headers.get("Content-Encoding"), answer.read()
    except urllib.error.HTTPError as error:
        return error.code, error.headers.get("Content-Encoding"), error.read()


def unpacked(body: bytes, encoding: str | None) -> str:
    packed = (encoding or "").strip().lower() == GZIP
    return (gzip.decompress(body) if packed else body).decode("utf-8", "replace")


def send(method: str, url: str, headers: dict, body: bytes | None) -> Reply:
    named = {"User-Agent": USER_AGENT, "Accept-Encoding": GZIP, **headers}
    request = urllib.request.Request(url, data=body, headers=named, method=method)
    try:
        status, encoding, answer = received(request)
        return Reply(status, unpacked(answer, encoding))
    except (
        urllib.error.URLError,
        OSError,
        EOFError,
        zlib.error,
        http.client.HTTPException,
    ) as error:
        reason = getattr(error, "reason", error)
        raise NetworkError(f"{method} {urlsplit(url).path} failed: {reason}") from None
