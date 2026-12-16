import inspect
import io
import json
from email.message import Message
from pathlib import Path
import typing
import unittest
from urllib.error import HTTPError
from urllib.parse import parse_qs, urlencode, urlsplit

from newsystem_pos import ApiError, ClientOptions, PkceAttempt, PosClient, models


class PresetResponse(io.BytesIO):
    def __init__(self, status, data, **headers):
        super().__init__(json.dumps(data).encode())
        self.status = status
        self.headers = Message()
        for name, value in headers.items():
            self.headers[name.replace("_", "-")] = str(value)


class FakeClient(PosClient):
    def __init__(self, *outcomes):
        super().__init__(ClientOptions(access_token="fixture", max_retry_delay=0))
        self.requests = []
        self.outcomes = iter(outcomes)

    def _open(self, request):
        self.requests.append(request)
        outcome = next(self.outcomes)
        if isinstance(outcome, OSError):
            raise outcome
        return outcome


class ClientTests(unittest.TestCase):
    def test_contract_types_are_importable(self):
        methods = [method for name, method in vars(PosClient.__mro__[1]).items() if not name.startswith("_")]
        contract_path = Path(__file__).resolve().parents[3] / "contracts" / "openapi.yaml"
        contract = json.loads(contract_path.read_text())
        self.assertEqual(len(methods), sum(map(len, contract["paths"].values())))
        for method in methods:
            self.assertIn("return", typing.get_type_hints(method))
        self.assertIn("from", models.PeriodFinanceSummary.__required_keys__)
        self.assertIn("barcode", models.CreateProductRequest.__optional_keys__)
        self.assertEqual(inspect.signature(PosClient.list_transactions).parameters["limit"].kind, inspect.Parameter.KEYWORD_ONLY)

    def test_get_retry_and_metadata(self):
        client = FakeClient(
            PresetResponse(429, {"code": "LIMIT"}, Retry_After=0),
            PresetResponse(200, {"products": []}, X_Request_ID="qa", RateLimit_Remaining=3),
        )
        response = client.list_products()
        self.assertEqual((len(client.requests), response.request_id, response.rate_remaining), (2, "qa", 3))
        self.assertEqual(client.requests[0].get_header("Authorization"), "Bearer fixture")

    def test_idempotent_update_keeps_the_same_payload(self):
        client = FakeClient(TimeoutError(), PresetResponse(200, {"id": "supplier"}))
        with self.assertRaises(ValueError):
            client.update_supplier("supplier", {})
        payload = {"idempotency_key": "fixture", "revision": 2}
        client.update_supplier("supplier", payload)
        self.assertEqual(len(client.requests), 2)
        self.assertEqual(client.requests[0].data, client.requests[1].data)

    def test_oauth_exchange_and_refresh_do_not_retry(self):
        client = FakeClient(PresetResponse(503, {"error": "service_unavailable"}))
        with self.assertRaises(ApiError) as failed:
            client.refresh_token("fixture", "refresh-example")
        self.assertEqual((failed.exception.status, failed.exception.code, len(client.requests)), (503, "service_unavailable", 1))
        self.assertIsNone(client.requests[0].get_header("Authorization"))
        self.assertEqual(parse_qs(client.requests[0].data.decode())["grant_type"], ["refresh_token"])

    def test_rate_limit_delay_is_not_shortened(self):
        client = FakeClient(PresetResponse(429, {"code": "LIMIT"}, Retry_After=30))
        with self.assertRaises(ApiError) as failure:
            client.list_products()
        self.assertEqual((failure.exception.status, failure.exception.retry_after, len(client.requests)), (429, 30, 1))

    def test_error_metadata_and_no_credential_in_repr(self):
        client = FakeClient(PresetResponse(403, {"code": "FORBIDDEN", "message": "No access", "details": {"scope": "sales:read"}},
                                           X_Request_ID="denied"))
        with self.assertRaises(ApiError) as failure:
            client.list_products()
        self.assertEqual(failure.exception.details, {"scope": "sales:read"})
        self.assertEqual(failure.exception.request_id, "denied")
        self.assertNotIn("fixture", repr(ClientOptions(access_token="fixture")))
        response = FakeClient(PresetResponse(200, {"access_token": "sensitive"})).get_health()
        self.assertNotIn("sensitive", repr(response))

    def test_origin_redirect_and_resource_validation(self):
        for value in ["http://example.com", "https://u:p@example.com", "https://example.com/path",
                      "https://example.com?x=1", "https://example.com\\path"]:
            with self.subTest(origin=value), self.assertRaises(ValueError):
                PosClient(ClientOptions(base_url=value))
        client = FakeClient(HTTPError("https://pos.newsystem.space", 302, "Found", Message(), io.BytesIO()))
        with self.assertRaises(ApiError) as failure:
            client.list_products()
        self.assertEqual((failure.exception.status, len(client.requests)), (302, 1))
        for value in [".", "..", "a/b", "a\\b"]:
            with self.assertRaises(ValueError):
                client.get_product_stock(value)
        # The built-in handler rejects redirects, including within the selected origin.
        handler = next(item for item in client._opener.handlers if type(item).__name__ == "_NoRedirect")
        self.assertIsNone(handler.redirect_request(None, None, 302, "Found", None, "https://other.example"))

    def test_oauth_state_and_redirect_validation(self):
        attempt = PkceAttempt.create()
        uri = "https://example.com/callback?site=qa"
        url = PosClient().authorization_url("fixture", uri, "products:read", attempt)
        self.assertEqual(urlsplit(url).path, "/integrations/authorize")
        query = parse_qs(urlsplit(url).query)
        self.assertEqual((query["code_challenge_method"], query["state"]), (["S256"], [attempt.state]))
        callback = uri + "&" + urlencode({"state": attempt.state, "code": "fixture"})
        self.assertEqual(attempt.callback_code(uri, callback), "fixture")
        for invalid in [callback + "&code=again", callback.replace("site=qa", "site=other"),
                        callback.replace("example.com", "other.example"), uri + "&state=%E2%98%83&code=fixture"]:
            with self.assertRaises(ValueError):
                attempt.callback_code(uri, invalid)

    def test_transaction_iteration_checks_cursor_progress(self):
        client = FakeClient(
            PresetResponse(200, {"sales": [{"id": "one"}], "next_before_seq": 9}),
            PresetResponse(200, {"sales": [{"id": "two"}], "next_before_seq": None}),
        )
        self.assertEqual([item["id"] for item in client.iterate_transactions(1)], ["one", "two"])
        self.assertEqual(parse_qs(urlsplit(client.requests[1].full_url).query), {"before_seq": ["9"], "limit": ["1"]})
        stale = FakeClient(
            PresetResponse(200, {"sales": [], "next_before_seq": 9}),
            PresetResponse(200, {"sales": [], "next_before_seq": 9}),
        )
        with self.assertRaises(ApiError) as failed:
            list(stale.iterate_transactions())
        self.assertEqual(failed.exception.code, "INVALID_CURSOR")


if __name__ == "__main__":
    unittest.main()
