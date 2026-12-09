"""Typed Python client for the New System POS merchant REST API."""

from __future__ import annotations

import base64
from dataclasses import dataclass, field
import hashlib
import secrets
from typing import Iterator, Mapping
from urllib.parse import parse_qsl, urlencode, urlsplit

from . import models
from ._merchant import MerchantClient
from ._transport import ApiError, ApiResponse, ClientOptions, LOOPBACK
from ._version import __version__

__all__ = ["ApiError", "ApiResponse", "ClientOptions", "PkceAttempt", "PosClient", "models", "__version__"]


def _base64url(value: bytes) -> str:
    return base64.urlsafe_b64encode(value).rstrip(b"=").decode("ascii")


@dataclass(frozen=True)
class PkceAttempt:
    verifier: str = field(repr=False)
    challenge: str
    state: str = field(repr=False)

    @classmethod
    def create(cls) -> PkceAttempt:
        verifier = secrets.token_urlsafe(48)
        challenge = _base64url(hashlib.sha256(verifier.encode("ascii")).digest())
        return cls(verifier, challenge, secrets.token_urlsafe(32))

    def callback_code(self, redirect_uri: str, callback_url: str) -> str:
        expected = _redirect(redirect_uri)
        actual = _redirect(callback_url, callback=True)
        if (expected.scheme, expected.netloc, expected.path) != (actual.scheme, actual.netloc, actual.path):
            raise ValueError("Unexpected authorization callback URI.")
        expected_query = parse_qsl(expected.query, keep_blank_values=True)
        actual_items = parse_qsl(actual.query, keep_blank_values=True)
        if any(actual_items.count(item) != expected_query.count(item) for item in expected_query):
            raise ValueError("Unexpected authorization callback query.")
        params = dict(actual_items)
        if any(sum(1 for key, _ in actual_items if key == name) > 1 for name in ("state", "code", "error")):
            raise ValueError("Duplicate OAuth callback parameters.")
        if not secrets.compare_digest(self.state.encode(), params.get("state", "").encode()):
            raise ValueError("OAuth state does not match.")
        if "error" in params or not params.get("code"):
            raise ValueError("Authorization did not return a code.")
        return params["code"]


def _redirect(uri: str, *, callback: bool = False):
    parsed = urlsplit(uri)
    if (
        not parsed.hostname or parsed.username is not None or parsed.password is not None or parsed.fragment
        or any(ch.isspace() or ch == "\\" for ch in uri)
        or (parsed.scheme != "https" and not (parsed.scheme == "http" and parsed.hostname in LOOPBACK))
    ):
        raise ValueError("Use an HTTPS redirect URI or an HTTP loopback URI.")
    if not callback and any(key in {"code", "state", "error"} for key, _ in parse_qsl(parsed.query, keep_blank_values=True)):
        raise ValueError("The redirect URI contains reserved OAuth parameters.")
    return parsed


class PosClient(MerchantClient):
    @classmethod
    def from_environment(cls, env: Mapping[str, str] | None = None) -> PosClient:
        return cls(ClientOptions.from_environment(env))

    def authorization_url(self, client_id: str, redirect_uri: str, scope: str, attempt: PkceAttempt) -> str:
        _redirect(redirect_uri)
        if not client_id.strip() or not scope.strip():
            raise ValueError("Client ID and scopes are required.")
        return self.base_url + "/integrations/authorize?" + urlencode({
            "client_id": client_id,
            "redirect_uri": redirect_uri,
            "response_type": "code",
            "code_challenge_method": "S256",
            "code_challenge": attempt.challenge,
            "state": attempt.state,
            "scope": scope,
        })

    def exchange_code(self, client_id: str, redirect_uri: str, code: str,
                      attempt: PkceAttempt) -> ApiResponse[models.IntegrationTokenResponse]:
        _redirect(redirect_uri)
        return self.exchange_integration_token({
            "grant_type": "authorization_code", "client_id": client_id, "redirect_uri": redirect_uri,
            "code": code, "code_verifier": attempt.verifier,
        })

    def refresh_token(self, client_id: str, refresh_token: str) -> ApiResponse[models.IntegrationTokenResponse]:
        return self.exchange_integration_token({
            "grant_type": "refresh_token", "client_id": client_id, "refresh_token": refresh_token,
        })

    def iterate_transactions(self, page_size: int = 50) -> Iterator[models.SaleTransactionDto]:
        if type(page_size) is not int or not 1 <= page_size <= 100:
            raise ValueError("Choose a page size between 1 and 100.")
        before = None
        while True:
            result = self.list_transactions(before_seq=before, limit=page_size)
            yield from result.data["sales"]
            upcoming = result.data.get("next_before_seq")
            if upcoming is None:
                return
            if before is not None and upcoming >= before:
                raise ApiError(result.status, "INVALID_CURSOR", "POS API returned a nonprogressing cursor.", result.request_id)
            before = upcoming
