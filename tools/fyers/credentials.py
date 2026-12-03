import hashlib
import json
import os
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path

REDIRECT_URI = "https://trade.fyers.in/api-login/redirect-uri/index.html"
REPOSITORY = Path(__file__).resolve().parents[2]
PRIVATE = 0o600
LOGIN = "python -m tools.fyers login"


class CredentialError(Exception):
    pass


class LoginNeeded(CredentialError):
    pass


@dataclass(frozen=True, repr=False)
class Credentials:
    app_id: str
    app_secret: str
    redirect_uri: str

    def __repr__(self) -> str:
        return "Credentials(<hidden>)"


@dataclass(frozen=True, repr=False)
class Token:
    app_id: str
    access_token: str
    issued_at: datetime | None
    expires_at: datetime | None

    def __repr__(self) -> str:
        return "Token(<hidden>)"

    def header(self) -> str:
        return f"{self.app_id}:{self.access_token}"


def outside(path: Path, repository: Path) -> Path:
    resolved = Path(path).expanduser().resolve()
    if resolved.is_relative_to(Path(repository).resolve()):
        raise CredentialError(
            f"{resolved} is inside the repository; keep it outside the repository"
        )
    return resolved


def read_object(path: Path, what: str) -> dict:
    try:
        data = json.loads(path.read_text())
    except json.JSONDecodeError:
        raise CredentialError(f"the {what} at {path} is not JSON") from None
    if not isinstance(data, dict):
        raise CredentialError(f"the {what} at {path} is not a JSON object")
    return data


def text_field(data: dict, name: str) -> str | None:
    value = data.get(name)
    return value if isinstance(value, str) and value else None


def load_credentials(path: Path, repository: Path = REPOSITORY) -> Credentials:
    resolved = outside(path, repository)
    if not resolved.is_file():
        raise CredentialError(f"no credentials file at {resolved}")
    data = read_object(resolved, "credentials file")
    app_id = text_field(data, "app_id")
    secret = text_field(data, "app_secret")
    if app_id is None or secret is None:
        raise CredentialError(
            f"the credentials file at {resolved} needs app_id and app_secret"
        )
    redirect = text_field(data, "redirect_uri") or REDIRECT_URI
    return Credentials(app_id, secret, redirect)


def app_id_hash(credentials: Credentials) -> str:
    joined = f"{credentials.app_id}:{credentials.app_secret}"
    return hashlib.sha256(joined.encode()).hexdigest()


def save_token(path: Path, token: Token, repository: Path = REPOSITORY) -> Path:
    resolved = outside(path, repository)
    resolved.parent.mkdir(parents=True, exist_ok=True)
    partial = resolved.with_name(resolved.name + ".partial")
    record = {
        "app_id": token.app_id,
        "access_token": token.access_token,
        "issued_at": token.issued_at.isoformat(),
        "expires_at": token.expires_at.isoformat(),
    }
    descriptor = os.open(partial, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, PRIVATE)
    with os.fdopen(descriptor, "w") as handle:
        json.dump(record, handle)
    os.chmod(partial, PRIVATE)
    os.replace(partial, resolved)
    return resolved


def load_token(path: Path, now: datetime, repository: Path = REPOSITORY) -> Token:
    resolved = outside(path, repository)
    if not resolved.is_file():
        raise LoginNeeded(f"no token at {resolved}: log in first with {LOGIN}")
    data = read_object(resolved, "token file")
    try:
        token = Token(
            data["app_id"],
            data["access_token"],
            datetime.fromisoformat(data["issued_at"]),
            datetime.fromisoformat(data["expires_at"]),
        )
    except (KeyError, TypeError, ValueError):
        raise LoginNeeded(
            f"the token at {resolved} is unreadable: log in again with {LOGIN}"
        ) from None
    if now >= token.expires_at:
        raise LoginNeeded(
            f"the token expired at {token.expires_at:%Y-%m-%d %H:%M} IST: log in again with {LOGIN}"
        )
    return token
