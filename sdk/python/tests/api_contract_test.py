"""Run synthetic SDK fixtures on loopback or an exact authorized QA build."""
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import string
from urllib.parse import parse_qsl, urlencode, urlsplit
from uuid import uuid4

from newsystem_pos import ApiError, ClientOptions, PkceAttempt, PosClient


def expect_error(status, operation):
    try:
        operation()
    except ApiError as error:
        assert error.status == status, (error.status, error.code)
    else:
        raise AssertionError(f"Expected HTTP {status}")


def run():
    origin = os.environ.get("NEWSYSTEM_POS_BASE_URL", "http://127.0.0.1:8797")
    parsed = urlsplit(origin)
    environment = os.environ.get("NEWSYSTEM_POS_QA_ENV")
    revision = os.environ.get("NEWSYSTEM_POS_QA_REVISION")
    qa_token = os.environ.get("NEWSYSTEM_POS_QA_ACCESS_SECRET")
    if parsed.scheme == "https":
        assert environment in {"staging", "sandbox"}
        assert origin == f"https://{environment}-pos.newsystem.space"
        assert revision and len(revision) == 40 and all(ch in string.hexdigits for ch in revision)
        assert qa_token and len(qa_token) == 64 and all(ch in string.hexdigits for ch in qa_token)
    else:
        assert parsed.scheme == "http" and parsed.hostname in {"127.0.0.1", "localhost", "::1"}
        qa_token = None

    class FixtureClient(PosClient):
        def _open(self, request):
            if qa_token is not None:
                request.add_unredirected_header("X-NewSystem-QA-Token", qa_token)
            return super()._open(request)

    def client(token=None):
        return FixtureClient(ClientOptions(base_url=origin, access_token=token, timeout=25, max_retries=0))

    public = client()
    health = public.get_health().data
    assert health["d1_connected"]
    if qa_token:
        assert health["environment"] == environment and health["git_commit"] == revision

    merchant = public.register_merchant({
        "merchant_name": "SDK Python QA", "outlet_name": "Cabang QA", "sector": "retail", "owner_name": "Pemilik QA",
        "email": f"python-sdk-{uuid4()}@newsystem-pos.test", "password": f"QA-{uuid4()}!a", "device_name": "SDK Python",
    }).data
    owner = client(merchant["token"])
    product_input = {
        "idempotency_key": str(uuid4()), "sku": "PY-QA", "name": "Barang QA", "category": "QA", "unit": "pcs",
        "price_idr": 6000, "cost_idr": 2000, "opening_stock_milli": 4000, "min_stock_milli": 0,
    }
    product = owner.create_product(product_input).data["product"]
    assert owner.create_product(product_input).data["product"]["id"] == product["id"]
    sale_ids = []
    for _ in range(2):
        sale_id = str(uuid4())
        sale_ids.append(sale_id)
        owner.commit_cash_sale({
            "transaction_id": sale_id, "idempotency_key": str(uuid4()),
            "items": [{"product_id": product["id"], "quantity_milli": 1000}],
            "was_offline": False, "order_discount_idr": 0, "tax_bps": 0, "cash_tendered_idr": 6000,
            "client_created_at": datetime.now(timezone.utc).isoformat(),
        })
    scope = "products:read inventory:read sales:read finance:read"
    uri = "https://example.com/python-pos-qa"
    app = owner.register_integration_app({"display_name": "SDK Python", "redirect_uri": uri, "scope": scope}).data
    attempt = PkceAttempt.create()
    consent = public.authorization_url(app["id"], uri, scope, attempt)
    authorize = owner.authorize_integration(dict(parse_qsl(urlsplit(consent).query))).data
    callback = uri + "?" + urlencode({"state": authorize["state"], "code": authorize["code"]})
    code = attempt.callback_code(uri, callback)

    initial = public.exchange_code(app["id"], uri, code, attempt).data
    expect_error(400, lambda: public.exchange_code(app["id"], uri, code, attempt))
    active = public.refresh_token(app["id"], initial["refresh_token"]).data
    assert active["access_token"] != initial["access_token"]
    expect_error(400, lambda: public.refresh_token(app["id"], initial["refresh_token"]))
    expect_error(401, lambda: client(initial["access_token"]).list_products())
    reader = client(active["access_token"])
    catalog = reader.list_products()
    assert catalog.request_id and catalog.data["products"][0]["id"] == product["id"]
    assert reader.get_product_stock(product["id"]).data["stock_milli"] == 2000
    assert [sale["id"] for sale in reader.iterate_transactions(1)] == list(reversed(sale_ids))
    assert reader.list_financial_journals().data["journals"]
    expect_error(403, lambda: reader.create_product(product_input))
    connection = owner.list_integration_connections().data["connections"][0]
    owner.revoke_integration_connection(connection["id"])
    expect_error(401, reader.list_products)

    contract = public.get_api_contract().data
    expected = Path(__file__).resolve().parents[3] / "contracts" / "openapi.yaml"
    assert contract == json.loads(expected.read_text())
    assert public.download_business_template("stock-opname").data
    print("Python SDK verified OpenAPI, idempotent product, PKCE, refresh rotation, scope, cursor pagination, journals and revocation.")


if __name__ == "__main__":
    run()
