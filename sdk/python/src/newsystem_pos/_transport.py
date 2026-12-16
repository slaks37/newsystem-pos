"""Bounded transport for the New System POS merchant API."""

from __future__ import annotations

from dataclasses import dataclass, field
from datetime import datetime, timezone
from email.message import Message
from email.utils import parsedate_to_datetime
from http.client import HTTPException
import json
import math
import os
import random
import time
from typing import Any, Generic, Mapping, TypeVar
from urllib.error import HTTPError, URLError
from urllib.parse import quote, urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener

from ._version import __version__

T = TypeVar("T")
LOOPBACK = {"127.0.0.1", "localhost", "::1"}
MAX_RESPONSE = 16 * 1024 * 1024
RETRYABLE = {429, 500, 502, 503, 504}


@dataclass(frozen=True)
class ClientOptions:
    base_url: str = "https://pos.newsystem.space"
    access_token: str | None = field(default=None, repr=False)
    timeout: float = 10
    max_retries: int = 2
    max_retry_delay: float = 2

    @classmethod
    def from_environment(cls, env: Mapping[str, str] | None = None) -> ClientOptions:
        values = os.environ if env is None else env
        return cls(
            base_url=values.get("NEWSYSTEM_POS_BASE_URL", "https://pos.newsystem.space"),
            access_token=values.get("NEWSYSTEM_POS_TOKEN"),
            timeout=float(values.get("NEWSYSTEM_POS_TIMEOUT_SECONDS", "10")),
            max_retries=int(values.get("NEWSYSTEM_POS_MAX_RETRIES", "2")),
            max_retry_delay=float(values.get("NEWSYSTEM_POS_MAX_RETRY_DELAY_SECONDS", "2")),
        )


@dataclass(frozen=True)
class ApiResponse(Generic[T]):
    data: T = field(repr=False)
    status: int
    request_id: str | None = None
    retry_after: float | None = None
    rate_limit: int | None = None
    rate_remaining: int | None = None
    rate_reset: int | None = None


class ApiError(Exception):
    def __init__(self, status: int, code: str, message: str, request_id: str | None = None,
                 retry_after: float | None = None, details: Any = None):
        super().__init__(message)
        self.status = status
        self.code = code
        self.request_id = request_id
        self.retry_after = retry_after
        self.details = details


class _NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def require_origin(value: str) -> str:
    parsed = urlsplit(value)
    loopback = parsed.scheme == "http" and parsed.hostname in LOOPBACK
    if (
        not parsed.hostname or parsed.username is not None or parsed.password is not None
        or parsed.query or parsed.fragment or parsed.path not in {"", "/"}
        or (parsed.scheme != "https" and not loopback)
        or any(ch.isspace() or ch == "\\" for ch in value)
    ):
        raise ValueError("Use an HTTPS API origin or an HTTP loopback origin.")
    if parsed.port is not None and not 1 <= parsed.port < 65536:
        raise ValueError("Invalid port in POS API origin.")
    return value.rstrip("/")


def path_segment(value: str) -> str:
    if not value or value in {".", ".."} or any(ch in value for ch in ("/", "\\")):
        raise ValueError("Invalid POS resource ID.")
    return quote(value, safe="")


def _bounded_number(value: float, upper: float) -> bool:
    return math.isfinite(value) and 0 <= value <= upper


def _header_int(headers: Message, *names: str) -> int | None:
    for name in names:
        value = headers.get(name)
        if value is not None and value.isascii() and value.isdigit() and len(value) <= 19:
            return int(value)
    return None


def _retry_after(headers: Message) -> float | None:
    raw = headers.get("Retry-After")
    if raw is None:
        return None
    seconds = _header_int(headers, "Retry-After")
    if seconds is not None:
        return float(seconds)
    if raw.isascii() and raw.isdigit():
        return math.inf
    try:
        date = parsedate_to_datetime(raw)
        date = date.replace(tzinfo=timezone.utc) if date.tzinfo is None else date
        return max(0, (date - datetime.now(timezone.utc)).total_seconds())
    except (ValueError, TypeError, OverflowError):
        return None


def _problem(status: int, headers: Message, raw: bytes) -> ApiError:
    data: Any
    try:
        data = json.loads(raw)
    except (ValueError, UnicodeError):
        data = {}
    data = data if isinstance(data, dict) else {}
    code = data.get("code") or data.get("error")
    message = data.get("message") or data.get("error_description")
    return ApiError(
        status, code if isinstance(code, str) else "HTTP_ERROR",
        message if isinstance(message, str) else "POS API returned an error.",
        headers.get("X-Request-ID"), _retry_after(headers), data.get("details"),
    )


class Transport:
    def __init__(self, options: ClientOptions | None = None):
        selected = options or ClientOptions()
        self.base_url = require_origin(selected.base_url)
        if (
            not _bounded_number(selected.timeout, 120) or selected.timeout == 0
            or type(selected.max_retries) is not int or not 0 <= selected.max_retries <= 5
            or not _bounded_number(selected.max_retry_delay, 60)
        ):
            raise ValueError("POS client timeout or retry settings are out of range.")
        self._timeout = selected.timeout
        self._max_retries = selected.max_retries
        self._max_retry_delay = selected.max_retry_delay
        self._opener = build_opener(_NoRedirect())
        self.set_access_token(selected.access_token)

    def set_access_token(self, token: str | None) -> None:
        if token is not None and (not token or any(not 33 <= ord(ch) < 127 for ch in token)):
            raise ValueError("Use a nonempty POS bearer token without whitespace.")
        self._token = token

    def _open(self, request: Request):
        return self._opener.open(request, timeout=self._timeout)

    def _request(self, method: str, path: str, *, query: Mapping[str, Any] | None = None,
                 body: Any = None, form: bool = False, text: bool = False,
                 authenticated: bool = False, idempotent: bool = False) -> ApiResponse[Any]:
        if not path.startswith("/api/v1/"):
            raise ValueError("Expected a POS API path.")
        url = self.base_url + path
        if query:
            encoded = urlencode({key: value for key, value in query.items() if value is not None}, doseq=True)
            if encoded:
                url += "?" + encoded
        headers = {
            "Accept": "text/csv" if text else "application/json",
            "User-Agent": f"NewSystemPOS-Python/{__version__}",
        }
        if authenticated and self._token is not None:
            headers["Authorization"] = f"Bearer {self._token}"
        if idempotent:
            key = body.get("idempotency_key") if isinstance(body, Mapping) else None
            if not isinstance(key, str) or not key.strip():
                raise ValueError("An idempotency key is required for this operation.")

        payload = None
        if form:
            headers["Content-Type"] = "application/x-www-form-urlencoded"
            payload = urlencode(body).encode()
        elif body is not None:
            headers["Content-Type"] = "application/json"
            payload = json.dumps(body, ensure_ascii=False, allow_nan=False).encode()

        safe = method == "GET" or idempotent
        for attempt in range(self._max_retries + 1):
            try:
                try:
                    with self._open(Request(url, payload, headers, method=method)) as response:
                        status, received = response.status, response.headers
                        raw = response.read(MAX_RESPONSE + 1)
                except HTTPError as error:
                    with error:
                        status, received, raw = error.code, error.headers, error.read(MAX_RESPONSE + 1)
            except (URLError, HTTPException, OSError, TimeoutError):
                if safe and attempt < self._max_retries:
                    time.sleep(self._delay(attempt))
                    continue
                raise ApiError(0, "TRANSPORT_ERROR", "POS API request failed or timed out.") from None

            retry_after = _retry_after(received)
            request_id = received.get("X-Request-ID")
            if not 200 <= status < 300:
                wait = self._delay(attempt) if retry_after is None else retry_after
                if safe and attempt < self._max_retries and status in RETRYABLE and wait <= self._max_retry_delay:
                    time.sleep(wait)
                    continue
                raise _problem(status, received, raw[:MAX_RESPONSE])

            try:
                if len(raw) > MAX_RESPONSE:
                    raise ValueError("Response exceeded the maximum size")
                data = raw.decode("utf-8") if text else json.loads(raw)
            except (ValueError, UnicodeError):
                raise ApiError(status, "INVALID_RESPONSE", "POS API returned an invalid response.", request_id) from None
            return ApiResponse(
                data, status, request_id, retry_after,
                _header_int(received, "RateLimit-Limit", "X-RateLimit-Limit"),
                _header_int(received, "RateLimit-Remaining", "X-RateLimit-Remaining"),
                _header_int(received, "RateLimit-Reset", "X-RateLimit-Reset"),
            )

        raise AssertionError("POS retry loop did not produce a response")

    def _delay(self, attempt: int) -> float:
        return random.uniform(0, min(self._max_retry_delay, 0.25 * (2 ** attempt)))
