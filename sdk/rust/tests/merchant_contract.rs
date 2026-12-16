use newsystem_pos_sdk::{ClientOptions, Error, PosClient};
use reqwest::header::{HeaderMap, HeaderValue};

fn fixture_client(options: ClientOptions) -> PosClient {
    let mut headers = HeaderMap::new();
    if let Ok(secret) = std::env::var("NEWSYSTEM_POS_QA_ACCESS_SECRET") {
        assert!(matches!(
            options.base_url.as_str(),
            "https://staging-pos.newsystem.space" | "https://sandbox-pos.newsystem.space"
        ));
        let mut value = HeaderValue::from_str(&secret).unwrap();
        value.set_sensitive(true);
        headers.insert("x-newsystem-qa-token", value);
    }
    PosClient::with_http_builder(options, reqwest::Client::builder().default_headers(headers))
        .unwrap()
}

#[tokio::test]
async fn merchant_contract() {
    let options = ClientOptions::from_env();
    if options.access_token.is_none() || std::env::var_os("NEWSYSTEM_POS_TEST_SALE_ID").is_none() {
        eprintln!("Run tests/integration/api_contract.mjs to exercise the real Worker fixture.");
        return;
    }
    let id = std::env::var("NEWSYSTEM_POS_TEST_SALE_ID").unwrap();
    let client = fixture_client(options);
    let products = client.list_products().await.unwrap();
    let product = products.data.products.first().unwrap();
    assert!(products.request_id.is_some());
    assert_eq!(
        client
            .get_product_stock(&product.id)
            .await
            .unwrap()
            .data
            .stock_milli,
        3000
    );
    assert_eq!(
        client
            .get_inventory_summary()
            .await
            .unwrap()
            .data
            .counts
            .active_products,
        1
    );
    assert!(!client
        .get_stock_movements()
        .await
        .unwrap()
        .data
        .movements
        .is_empty());
    let sale = client.get_transaction_details(&id).await.unwrap().data;
    assert_eq!(sale.grand_total_idr, 25_000);
    assert_eq!(sale.items[0].quantity_milli, 1000);
    let first = client.list_transactions(None, Some(1)).await.unwrap().data;
    let second = client
        .list_transactions(first.next_before_seq, Some(1))
        .await
        .unwrap()
        .data;
    assert_ne!(first.sales[0].id, second.sales[0].id);
    assert_eq!(second.next_before_seq, None);
    assert_eq!(
        client
            .get_profit_summary()
            .await
            .unwrap()
            .data
            .gross_profit_idr,
        30_000
    );
    assert!(!client
        .list_financial_journals()
        .await
        .unwrap()
        .data
        .journals
        .is_empty());
    assert!(matches!(
        client.get_transaction_details("missing").await,
        Err(Error::Http { status: 404, .. })
    ));
}

#[tokio::test]
async fn cashier_shift_contract() {
    let Ok(id) = std::env::var("NEWSYSTEM_POS_TEST_SHIFT_ID") else {
        return;
    };
    let client = fixture_client(ClientOptions::from_env());
    let response = client.get_cashier_shift(&id, None).await.unwrap();
    assert!(response.request_id.is_some());
    assert_eq!(response.data.shift.id, id);
    assert_eq!(response.data.shift.discrepancy_idr, Some(-1000));
    assert_eq!(response.data.shift.late_sales_idr, 6000);
    assert!(client
        .list_cashier_shifts(None)
        .await
        .unwrap()
        .data
        .shifts
        .iter()
        .any(|shift| shift.id == id));
}

#[tokio::test]
async fn stocktake_contract() {
    let Ok(id) = std::env::var("NEWSYSTEM_POS_TEST_STOCKTAKE_ID") else {
        return;
    };
    let client = fixture_client(ClientOptions::from_env());
    let result = client.get_stocktake(&id).await.unwrap();
    assert!(result.request_id.is_some());
    assert_eq!(
        result.data.summary.status,
        newsystem_pos_sdk::StocktakeStatus::Applied
    );
    assert_eq!(result.data.lines[0].counted_milli, Some(0));
    assert_eq!(result.data.lines[1].difference_milli, Some(2250));
    let other = client.list_stocktakes(None).await.unwrap().data.stocktakes;
    assert!(other.iter().any(|sheet| sheet.id == id));
}

#[tokio::test]
async fn supplier_contract() {
    let Ok(id) = std::env::var("NEWSYSTEM_POS_TEST_SUPPLIER_ID") else {
        return;
    };
    let client = fixture_client(ClientOptions::from_env());
    let result = client.get_supplier(&id).await.unwrap();
    assert!(result.request_id.is_some());
    assert_eq!(result.data.code, "SUP-01");
    assert!(result.data.active);
    assert_eq!(result.data.revision, 4);
    assert_eq!(
        client
            .list_suppliers(None, Some("SUP"), Some("active"))
            .await
            .unwrap()
            .data
            .suppliers
            .len(),
        1
    );
}

#[tokio::test]
async fn purchase_contract() {
    let Ok(id) = std::env::var("NEWSYSTEM_POS_TEST_PURCHASE_ID") else {
        return;
    };
    let client = fixture_client(ClientOptions::from_env());
    let purchase = client.get_purchase(&id).await.unwrap();
    assert!(purchase.request_id.is_some());
    assert_eq!(
        purchase.data.summary.status,
        newsystem_pos_sdk::PurchaseStatus::Received
    );
    assert_eq!(
        purchase.data.summary.document_reference.as_deref(),
        Some("SJ-QA-01")
    );
    assert_eq!(purchase.data.summary.total_idr, 15_000);
    assert_eq!(purchase.data.lines[0].ordered.quantity_milli, 5000);
    assert!(client
        .list_purchases(None)
        .await
        .unwrap()
        .data
        .orders
        .iter()
        .any(|order| order.id == id));
}

#[tokio::test]
async fn expense_contract() {
    let Ok(id) = std::env::var("NEWSYSTEM_POS_TEST_EXPENSE_ID") else {
        return;
    };
    let client = fixture_client(ClientOptions::from_env());
    let entry = client.get_expense(&id).await.unwrap();
    assert!(entry.request_id.is_some());
    assert_eq!(
        entry.data.details.funding,
        newsystem_pos_sdk::ExpenseFunding::Bank
    );
    assert_eq!(
        entry.data.reversal_reason.as_deref(),
        Some("Bukti transaksi salah")
    );
    assert_eq!(
        client
            .list_expenses(None)
            .await
            .unwrap()
            .data
            .expenses
            .len(),
        2
    );
    let from = std::env::var("NEWSYSTEM_POS_TEST_PERIOD_FROM").unwrap();
    let through = std::env::var("NEWSYSTEM_POS_TEST_PERIOD_THROUGH").unwrap();
    let summary = client
        .get_period_finance(&from, &through)
        .await
        .unwrap()
        .data;
    assert_eq!(summary.profit_after_expenses_idr, 5500);
}

#[tokio::test]
async fn supplier_payable_contract() {
    let Ok(id) = std::env::var("NEWSYSTEM_POS_TEST_PAYABLE_ID") else {
        return;
    };
    let client = fixture_client(ClientOptions::from_env());
    let detail = client.get_supplier_payable(&id, None).await.unwrap();
    assert!(detail.request_id.is_some());
    assert_eq!(detail.data.payable.total_idr, 15000);
    assert_eq!(detail.data.payable.outstanding_idr, 0);
    assert_eq!(detail.data.entries.len(), 4);
    assert!(detail
        .data
        .entries
        .iter()
        .any(|entry| entry.reversed_at.is_some()));
    assert_eq!(
        client
            .list_supplier_payables(None)
            .await
            .unwrap()
            .data
            .payables
            .len(),
        1
    );
}

#[tokio::test]
async fn split_payment_contract() {
    let Ok(id) = std::env::var("NEWSYSTEM_POS_TEST_SPLIT_ID") else {
        return;
    };
    let client = fixture_client(ClientOptions::from_env());
    let sale = client.get_transaction_details(&id).await.unwrap().data;
    assert_eq!(sale.payment_method, newsystem_pos_sdk::PaymentMethod::Split);
    assert_eq!(
        sale.payment_verification,
        newsystem_pos_sdk::PaymentVerificationState::Refunded
    );
    assert_eq!(sale.bank_tender.unwrap().amount_idr, 6000);
    assert_eq!(sale.bank_refund_reference.as_deref(), Some("OUT-QA-9001"));
}
