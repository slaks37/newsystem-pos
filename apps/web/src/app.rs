//! New System POS Main Leptos 0.8 CSR Application Shell.
//! Implements local-first Cashier POS, IndexedDB durable outbox & restart recovery,
//! real-time Durable Object WebSocket synchronization, Inventory Ledger, and Owner Finance Center.

mod bank_tender;
use bank_tender::{BankCheckout, BankTenderFields};
mod catalog_bulk;
mod crm;
mod devices;
mod expenses;
mod growth;
mod held_carts;
mod home;
mod menu;
mod orders;
use menu::{MenuBook, Picture};
mod partnership;
mod payables;
mod promo;
mod purchases;
use promo::Deal;
mod score;
mod shifts;
mod stocktake;
mod suppliers;
mod training;
mod vision;
use expenses::ExpensesView;
use growth::GrowthView;
use held_carts::{HeldCarts, HeldCartsView};
use payables::SupplierPayablesView;
use purchases::PurchasesView;
use shifts::CashierShiftsView;
use stocktake::StocktakeView;
use suppliers::SuppliersView;

use std::cell::RefCell;

use leptos::prelude::*;
use newsystem_pos_domain::{price_cash_sale, CatalogItemSnapshot};
use newsystem_pos_shared_types::{
    format_wib_timestamp, new_uuid_v7, now_utc_rfc3339, AuthContextDto, CreateProductRequest,
    CreateStaffDeviceRequest, CustomerMembership, FinancialReportSummaryDto, ForgotPasswordRequest,
    GrowthOutlet, HeldCart, InventoryMovementDto, JournalEntryDto, LoginRequest, MoneyIdr,
    OfflineTxState, PaymentMethod, PaymentVerificationState, Permission, ProductDto,
    ProductStockSnapshot, PushCashSaleCommand, QuantityMilli, RealtimeServerMessage,
    RefundSaleRequest, RegisterMerchantRequest, ResetPasswordRequest, Role, SaleLineInputDto,
    SaleTransactionDto, SectorCode, StockAdjustmentRequest, SyncEventEnvelope, SyncOperatingMode,
};
use newsystem_pos_storage_indexeddb::LocalStore;
use newsystem_pos_sync_engine::OutboxRecord;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

use crate::api;
use crate::i18n::Lang;

thread_local! {
    static ACTIVE_WS: RefCell<Option<web_sys::WebSocket>> = const { RefCell::new(None) };
    static SYNC_IN_FLIGHT: RefCell<bool> = const { RefCell::new(false) };
    static LAST_CLOUD_REFRESH_MS: RefCell<f64> = const { RefCell::new(0.0) };
    static WS_CONSECUTIVE_FAILS: RefCell<u32> = const { RefCell::new(0) };
    static WS_NEXT_RETRY_MS: RefCell<f64> = const { RefCell::new(0.0) };
    static WS_DISABLED_BY_PROXY: RefCell<bool> = const { RefCell::new(false) };
    static LAST_POLL_MS: RefCell<f64> = const { RefCell::new(0.0) };
}

fn reset_ws_backoff() {
    WS_CONSECUTIVE_FAILS.with(|c| *c.borrow_mut() = 0);
    WS_NEXT_RETRY_MS.with(|c| *c.borrow_mut() = 0.0);
    WS_DISABLED_BY_PROXY.with(|c| *c.borrow_mut() = false);
}

fn page_is_visible() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .map(|d| !d.hidden())
        .unwrap_or(true)
}

impl ActiveTab {
    fn uses_cloud_views(self) -> bool {
        matches!(
            self,
            Self::Sell
                | Self::Bundles
                | Self::Catalog
                | Self::Stocktake
                | Self::Purchases
                | Self::Transactions
                | Self::Reports
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Sell,
    Shifts,
    Catalog,
    Bundles,
    Stocktake,
    Suppliers,
    Purchases,
    Transactions,
    Reports,
    Expenses,
    Customers,
    Growth,
    Training,
    Partnership,
    Payables,
    Devices,
    ConnectAi,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct CartItem {
    product_id: String,
    sku: String,
    name: String,
    unit: String,
    unit_price_idr: i64,
    unit_cost_idr: i64,
    quantity_milli: i64,
}

impl CartItem {
    fn from_product(product: ProductDto, quantity_milli: i64) -> Self {
        Self {
            product_id: product.id,
            sku: product.sku,
            name: product.name,
            unit: product.unit,
            unit_price_idr: product.price_idr,
            unit_cost_idr: product.cost_idr,
            quantity_milli,
        }
    }

    fn sale_line(&self) -> SaleLineInputDto {
        SaleLineInputDto {
            product_id: self.product_id.clone(),
            quantity_milli: self.quantity_milli,
            discount_idr: 0,
            custom_unit_price_idr: None,
        }
    }
}

#[derive(Clone, Copy)]
struct AppState {
    lang: RwSignal<Lang>,
    auth: RwSignal<Option<AuthContextDto>>,
    discount: RwSignal<Deal>,
    rate: RwSignal<i32>,
    apply_ppn: RwSignal<bool>,
    order_note: RwSignal<String>,
    home: RwSignal<bool>,
    active_tab: RwSignal<ActiveTab>,
    shift_id: RwSignal<Option<String>>,
    sync_mode: RwSignal<SyncOperatingMode>,
    ws_connected: RwSignal<bool>,
    connected_peers: RwSignal<usize>,
    last_outlet_seq: RwSignal<i64>,
    last_sync_at: RwSignal<Option<String>>,
    products: RwSignal<Vec<ProductDto>>,
    outbox: RwSignal<Vec<OutboxRecord>>,
    transactions: RwSignal<Vec<SaleTransactionDto>>,
    report: RwSignal<Option<FinancialReportSummaryDto>>,
    ledger: RwSignal<Vec<InventoryMovementDto>>,
    journals: RwSignal<Vec<JournalEntryDto>>,
    cart: RwSignal<Vec<CartItem>>,
    resumed_cart: RwSignal<Option<HeldCart>>,
    receipt_modal: RwSignal<Option<SaleTransactionDto>>,
    toast: RwSignal<Option<(String, bool)>>,
}

impl AppState {
    fn new() -> Self {
        Self {
            lang: RwSignal::new(Lang::Id),
            auth: RwSignal::new(None),
            discount: RwSignal::new(Deal::Cash(0)),
            rate: RwSignal::new(1100i32),
            apply_ppn: RwSignal::new(false),
            order_note: RwSignal::new(String::new()),
            home: RwSignal::new(true),
            active_tab: RwSignal::new(if app_route_is("/app/growth") {
                ActiveTab::Growth
            } else if app_route_is("/app/training") {
                ActiveTab::Training
            } else if app_route_is("/app/partnership") {
                ActiveTab::Partnership
            } else {
                ActiveTab::Sell
            }),
            shift_id: RwSignal::new(None),
            sync_mode: RwSignal::new(SyncOperatingMode::Offline),
            ws_connected: RwSignal::new(false),
            connected_peers: RwSignal::new(0),
            last_outlet_seq: RwSignal::new(0),
            last_sync_at: RwSignal::new(None),
            products: RwSignal::new(Vec::new()),
            outbox: RwSignal::new(Vec::new()),
            transactions: RwSignal::new(Vec::new()),
            report: RwSignal::new(None),
            ledger: RwSignal::new(Vec::new()),
            journals: RwSignal::new(Vec::new()),
            cart: RwSignal::new(Vec::new()),
            resumed_cart: RwSignal::new(None),
            receipt_modal: RwSignal::new(None),
            toast: RwSignal::new(None),
        }
    }

    fn notify(&self, msg: impl Into<String>, is_error: bool) {
        self.toast.set(Some((msg.into(), is_error)));
    }
}

fn close_active_ws() {
    ACTIVE_WS.with(|cell| {
        if let Some(ws) = cell.borrow_mut().take() {
            let _ = ws.close();
        }
    });
}

fn browser_is_online() -> bool {
    web_sys::window()
        .map(|w| w.navigator().on_line())
        .unwrap_or(true)
}

/// Hydrate local IndexedDB snapshot (auth, catalog, durable outbox, local receipts) on boot.
fn hydrate_from_indexeddb(state: AppState) {
    spawn_local(async move {
        let Ok(store) = LocalStore::open().await else {
            return;
        };
        if let Ok(code) = store.load_lang().await {
            state.lang.set(Lang::from_code(&code));
        }
        if let Ok((seq, last_ts)) = store.load_cursor().await {
            state.last_outlet_seq.set(seq);
            state.last_sync_at.set(last_ts);
        }
        if let Ok(prods) = store.list_products().await {
            state.products.set(prods);
        }
        if let Ok(ob) = store.list_outbox().await {
            state.outbox.set(ob);
        }
        if let Ok(txs) = store.list_transactions().await {
            state.transactions.set(txs);
        }
        if let Ok(Some(saved_auth)) = store.load_auth().await {
            state.shift_id.set(
                store
                    .load_active_cashier_shift(&saved_auth)
                    .await
                    .unwrap_or_default(),
            );
            state.auth.set(Some(saved_auth.clone()));
            if browser_is_online() {
                connect_and_sync(state, saved_auth);
            } else {
                state.sync_mode.set(SyncOperatingMode::Offline);
            }
        }
    });
}

/// Refresh catalog, sales, and owner reports from cloud (best-effort when online).
fn refresh_cloud_views(state: AppState, auth: AuthContextDto) {
    LAST_CLOUD_REFRESH_MS.with(|cell| *cell.borrow_mut() = js_sys::Date::now());
    let tab = state.active_tab.get_untracked();
    let on_home = tab == ActiveTab::Sell && state.home.get_untracked() && auth.role == Role::Owner;
    let need_catalog = matches!(
        tab,
        ActiveTab::Sell
            | ActiveTab::Bundles
            | ActiveTab::Catalog
            | ActiveTab::Stocktake
            | ActiveTab::Purchases
    ) || state.products.with_untracked(Vec::is_empty);
    let need_sales = tab == ActiveTab::Transactions;
    let need_report =
        auth.role.has_permission(Permission::ReportsRead) && (tab == ActiveTab::Reports || on_home);
    let need_ledger =
        auth.role.has_permission(Permission::InventoryRead) && tab == ActiveTab::Catalog;
    let need_journals =
        auth.role.has_permission(Permission::FinanceRead) && tab == ActiveTab::Reports;

    if !need_catalog && !need_sales && !need_report && !need_ledger && !need_journals {
        return;
    }

    spawn_local(async move {
        let Ok(store) = LocalStore::open().await else {
            return;
        };
        if need_catalog {
            match api::fetch_catalog(&auth.token).await {
                Ok(cat) => {
                    // Re-apply pending offline stock deductions so UI never overstates local available stock
                    let pending = store.list_outbox().await.unwrap_or_default();
                    let mut adjusted = cat.products;
                    for rec in &pending {
                        for line in &rec.command.items {
                            if let Some(p) = adjusted.iter_mut().find(|p| p.id == line.product_id) {
                                if !p.is_service {
                                    p.stock_milli -= line.quantity_milli;
                                }
                            }
                        }
                    }
                    let _ = store.replace_catalog(&adjusted).await;
                    let now = now_utc_rfc3339();
                    let _ = store.save_cursor(cat.latest_outlet_seq, &now).await;
                    state.products.set(adjusted);
                    state.last_outlet_seq.set(cat.latest_outlet_seq);
                    state.last_sync_at.set(Some(now));
                    state.sync_mode.set(SyncOperatingMode::CloudConnected);
                }
                Err(e) if e.is_network() => {
                    state.sync_mode.set(SyncOperatingMode::Offline);
                    return;
                }
                Err(_) => {}
            }
        }

        if need_sales {
            match api::fetch_sales(&auth.token).await {
                Ok(remote_sales) => {
                    for tx in &remote_sales {
                        let _ = store.put_transaction(tx).await;
                    }
                    if let Ok(all_txs) = store.list_transactions().await {
                        state.transactions.set(all_txs);
                    }
                }
                Err(e) if e.is_network() => {
                    state.sync_mode.set(SyncOperatingMode::Offline);
                    return;
                }
                Err(_) => {}
            }
        }

        if need_report {
            match api::fetch_report_summary(&auth.token).await {
                Ok(rep) => state.report.set(Some(rep)),
                Err(e) if e.is_network() => {
                    state.sync_mode.set(SyncOperatingMode::Offline);
                    return;
                }
                Err(_) => {}
            }
        }
        if need_ledger {
            if let Ok(movs) = api::fetch_inventory_ledger(&auth.token).await {
                state.ledger.set(movs);
            }
        }
        if need_journals {
            if let Ok(js) = api::fetch_journals(&auth.token).await {
                state.journals.set(js);
            }
        }
    });
}

/// Flush durable IndexedDB `tx_outbox` FIFO to Cloudflare Worker `/api/v1/sync/push`.
fn flush_outbox(state: AppState) {
    let Some(auth) = state.auth.get_untracked() else {
        return;
    };
    if !browser_is_online() {
        state.sync_mode.set(SyncOperatingMode::Offline);
        return;
    }
    let already_running = SYNC_IN_FLIGHT.with(|c| {
        let mut flag = c.borrow_mut();
        if *flag {
            true
        } else {
            *flag = true;
            false
        }
    });
    if already_running {
        return;
    }

    spawn_local(async move {
        let Ok(store) = LocalStore::open().await else {
            SYNC_IN_FLIGHT.with(|c| *c.borrow_mut() = false);
            return;
        };

        let pending = store.list_outbox().await.unwrap_or_default();
        if pending.is_empty() {
            SYNC_IN_FLIGHT.with(|c| *c.borrow_mut() = false);
            return;
        }

        state.sync_mode.set(SyncOperatingMode::Syncing);
        let mut any_network_err = false;
        let mut capacity_limited = false;
        let mut synced_count = 0usize;

        for mut rec in pending {
            let _ = rec.transition_to(OfflineTxState::Syncing, now_utc_rfc3339());
            let _ = store.put_outbox(&rec).await;

            match api::push_cash_sale(&auth.token, &rec.command).await {
                Ok(resp) => {
                    // A later pull/catalog refresh advances the outlet cursor. A sale
                    // response alone does not establish that earlier events were applied.
                    if let Err(error) = store.acknowledge_sale(&resp.transaction).await {
                        state.notify(format!("Struk belum tersimpan di perangkat: {error}"), true);
                        break;
                    }
                    // Update open receipt modal if showing this transaction
                    if let Some(open) = state.receipt_modal.get_untracked() {
                        if open.id == resp.transaction.id {
                            state.receipt_modal.set(Some(resp.transaction.clone()));
                        }
                    }
                    synced_count += 1;
                }
                Err(api::ApiError::NetworkOffline(msg)) => {
                    let _ = rec.transition_to(OfflineTxState::PendingCloudSync, now_utc_rfc3339());
                    rec.retry_count += 1;
                    rec.last_error = Some(msg);
                    let _ = store.put_outbox(&rec).await;
                    any_network_err = true;
                    break;
                }
                Err(other) => {
                    capacity_limited = matches!(
                        &other,
                        api::ApiError::Server {
                            status: 429 | 503,
                            ..
                        }
                    );
                    let _ = rec.transition_to(OfflineTxState::PendingCloudSync, now_utc_rfc3339());
                    rec.retry_count += 1;
                    rec.last_error = Some(other.display_message());
                    let _ = store.put_outbox(&rec).await;
                    state.notify(
                        format!("Sinkronisasi gagal: {}", other.display_message()),
                        true,
                    );
                    if capacity_limited {
                        break;
                    }
                }
            }
        }

        if let Ok(rem) = store.list_outbox().await {
            state.outbox.set(rem);
        }
        if let Ok(txs) = store.list_transactions().await {
            state.transactions.set(txs);
        }

        SYNC_IN_FLIGHT.with(|c| *c.borrow_mut() = false);

        if any_network_err {
            state.sync_mode.set(SyncOperatingMode::Offline);
        } else if capacity_limited {
            state.sync_mode.set(SyncOperatingMode::CapacityLimited);
        } else {
            state.sync_mode.set(SyncOperatingMode::CloudConnected);
            if synced_count > 0 {
                let lang = state.lang.get_untracked();
                state.notify(
                    format!(
                        "{synced_count} {}",
                        lang.t(
                            "transaksi offline tersinkronisasi ke cloud",
                            "offline transaction(s) synced to cloud"
                        )
                    ),
                    false,
                );
                refresh_cloud_views(state, auth);
            }
        }
    });
}

/// Apply incoming real-time `SyncEventEnvelope` from Durable Object WebSocket.
fn apply_realtime_event(state: AppState, auth: AuthContextDto, ev: SyncEventEnvelope) {
    spawn_local(async move {
        let Ok(store) = LocalStore::open().await else {
            return;
        };
        if store.has_applied_event(&ev.event_id).await.unwrap_or(false) {
            return;
        }
        let _ = store.mark_event_applied(&ev.event_id).await;
        let now = now_utc_rfc3339();
        let cur_seq = state.last_outlet_seq.get_untracked();
        let had_gap = ev.outlet_seq > cur_seq + 1;
        // If a sequence gap occurred while disconnected, pull missed events via authoritative cursor
        if had_gap {
            if let Ok(feed) = api::pull_sync_events(&auth.token, cur_seq).await {
                for missed in &feed.events {
                    let _ = store.mark_event_applied(&missed.event_id).await;
                }
                let _ = store.save_cursor(feed.latest_outlet_seq, &now).await;
                state.last_outlet_seq.set(feed.latest_outlet_seq);
                state.last_sync_at.set(Some(now.clone()));
            }
        }
        if ev.outlet_seq > state.last_outlet_seq.get_untracked() {
            let _ = store.save_cursor(ev.outlet_seq, &now).await;
            state.last_outlet_seq.set(ev.outlet_seq);
            state.last_sync_at.set(Some(now));
        }

        match ev.event_type.as_str() {
            "ProductCreated" => {
                if let Ok(prod) = serde_json::from_value::<ProductDto>(ev.payload.clone()) {
                    let _ = store.upsert_product(&prod).await;
                    if let Ok(list) = store.list_products().await {
                        state.products.set(list);
                    }
                }
            }
            "SaleCompleted" => {
                #[derive(serde::Deserialize)]
                struct SaleCompletedPayload {
                    transaction: SaleTransactionDto,
                    #[serde(default)]
                    updated_stock: Vec<ProductStockSnapshot>,
                }
                if !had_gap {
                    if let Ok(payload) =
                        serde_json::from_value::<SaleCompletedPayload>(ev.payload.clone())
                    {
                        let _ = store.put_transaction(&payload.transaction).await;
                        if let Ok(txs) = store.list_transactions().await {
                            state.transactions.set(txs);
                        }
                        if !payload.updated_stock.is_empty() {
                            let pending = store.list_outbox().await.unwrap_or_default();
                            let mut prods = store.list_products().await.unwrap_or_default();
                            for snap in &payload.updated_stock {
                                if let Some(p) = prods.iter_mut().find(|p| p.id == snap.product_id)
                                {
                                    let pending_deduct: i64 = pending
                                        .iter()
                                        .flat_map(|r| r.command.items.iter())
                                        .filter(|line| line.product_id == snap.product_id)
                                        .map(|line| line.quantity_milli)
                                        .sum();
                                    p.stock_milli = snap.stock_milli - pending_deduct;
                                    let _ = store.upsert_product(p).await;
                                }
                            }
                            state.products.set(prods);
                        }
                        let tab = state.active_tab.get_untracked();
                        let on_home = tab == ActiveTab::Sell
                            && state.home.get_untracked()
                            && auth.role == Role::Owner;
                        if matches!(tab, ActiveTab::Reports | ActiveTab::Catalog) || on_home {
                            refresh_cloud_views(state, auth);
                        }
                        return;
                    }
                }
                refresh_cloud_views(state, auth);
            }
            "SaleRefunded" | "InventoryAdjusted" | "InventoryCountApplied" | "PurchaseReceived" => {
                // Refresh only the currently active view's authoritative data
                refresh_cloud_views(state, auth);
            }
            _ => {}
        }
    });
}

/// Open authenticated WebSocket connection to `OutletCoordinator` Durable Object (Hibernation).
fn open_realtime_ws(state: AppState, auth: AuthContextDto) {
    close_active_ws();
    if !browser_is_online() {
        state.ws_connected.set(false);
        state.sync_mode.set(SyncOperatingMode::Offline);
        return;
    }
    if WS_DISABLED_BY_PROXY.with(|c| *c.borrow()) {
        return;
    }

    let url = api::ws_url_for_token(&auth.token);
    let Ok(ws) = web_sys::WebSocket::new(&url) else {
        return;
    };

    let opened = std::rc::Rc::new(std::cell::Cell::new(false));
    let opened_onopen = opened.clone();
    let opened_onclose = opened;

    let auth_msg = auth.clone();
    let onmessage = Closure::<dyn FnMut(web_sys::MessageEvent)>::wrap(Box::new(
        move |e: web_sys::MessageEvent| {
            let Some(text) = e.data().as_string() else {
                return;
            };
            if text == "pong" {
                return;
            }
            if let Ok(msg) = serde_json::from_str::<RealtimeServerMessage>(&text) {
                match msg {
                    RealtimeServerMessage::Connected {
                        connected_peers, ..
                    } => {
                        state.ws_connected.set(true);
                        state.connected_peers.set(connected_peers);
                        state.sync_mode.set(SyncOperatingMode::CloudConnected);
                    }
                    RealtimeServerMessage::Event { event } => {
                        apply_realtime_event(state, auth_msg.clone(), event);
                    }
                    RealtimeServerMessage::SyncRequired { .. } => {
                        refresh_cloud_views(state, auth_msg.clone());
                    }
                }
            }
        },
    ));
    ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    onmessage.forget();

    let auth_open = auth.clone();
    let onopen = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_| {
        opened_onopen.set(true);
        reset_ws_backoff();
        state.ws_connected.set(true);
        state.sync_mode.set(SyncOperatingMode::CloudConnected);
        flush_outbox(state);
        let elapsed_ms = LAST_CLOUD_REFRESH_MS.with(|cell| js_sys::Date::now() - *cell.borrow());
        if elapsed_ms >= 2_000.0 {
            refresh_cloud_views(state, auth_open.clone());
        }
    }));
    ws.set_onopen(Some(onopen.as_ref().unchecked_ref()));
    onopen.forget();

    let onclose = Closure::<dyn FnMut(web_sys::CloseEvent)>::wrap(Box::new(move |_| {
        state.ws_connected.set(false);
        if !browser_is_online() {
            state.sync_mode.set(SyncOperatingMode::Offline);
            return;
        }
        if !opened_onclose.get() {
            let fails = WS_CONSECUTIVE_FAILS.with(|c| {
                let mut v = c.borrow_mut();
                *v = v.saturating_add(1);
                *v
            });
            // If HTTP API is already connected but WS handshake fails 3x in a row,
            // an edge reverse proxy (e.g. Vercel HTTP rewrite) does not support WS upgrades.
            // Stop retrying WS and fall back to lightweight visible-tab cursor polling.
            if fails >= 3 && state.sync_mode.get_untracked() == SyncOperatingMode::CloudConnected {
                WS_DISABLED_BY_PROXY.with(|c| *c.borrow_mut() = true);
            } else {
                let backoff_ms = match fails {
                    1 => 10_000.0,
                    2 => 30_000.0,
                    3 => 60_000.0,
                    _ => 300_000.0,
                };
                WS_NEXT_RETRY_MS.with(|c| *c.borrow_mut() = js_sys::Date::now() + backoff_ms);
            }
        } else {
            WS_NEXT_RETRY_MS.with(|c| *c.borrow_mut() = js_sys::Date::now() + 5_000.0);
        }
    }));
    ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));
    onclose.forget();

    ACTIVE_WS.with(|cell| {
        *cell.borrow_mut() = Some(ws);
    });
}

async fn update_active_shift(state: AppState, auth: &AuthContextDto, id: Option<String>) {
    if !state
        .auth
        .get_untracked()
        .as_ref()
        .is_some_and(|current| current.token == auth.token)
    {
        return;
    }
    state.shift_id.set(id.clone());
    if let Ok(store) = LocalStore::open().await {
        let _ = store.save_active_cashier_shift(auth, id.as_ref()).await;
    }
}

fn connect_and_sync(state: AppState, auth: AuthContextDto) {
    reset_ws_backoff();
    if auth.role.has_permission(Permission::SalesCreate) {
        let session = auth.clone();
        spawn_local(async move {
            if let Ok(shifts) = api::fetch_cashier_shifts(&session.token, None).await {
                update_active_shift(state, &session, shifts.active_shift.map(|shift| shift.id))
                    .await;
            }
        });
    }
    open_realtime_ws(state, auth.clone());
    flush_outbox(state);
    refresh_cloud_views(state, auth);
}

#[component]
pub fn App() -> impl IntoView {
    let state = AppState::new();
    provide_context(state);

    // Boot hydration + online/offline browser event listeners + heartbeat/reconnect loop
    Effect::new(move |_| {
        hydrate_from_indexeddb(state);

        if let Some(win) = web_sys::window() {
            let on_online = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_| {
                if let Some(auth) = state.auth.get_untracked() {
                    state.sync_mode.set(SyncOperatingMode::Syncing);
                    connect_and_sync(state, auth);
                }
            }));
            let _ =
                win.add_event_listener_with_callback("online", on_online.as_ref().unchecked_ref());
            on_online.forget();

            let on_offline = Closure::<dyn FnMut(web_sys::Event)>::wrap(Box::new(move |_| {
                state.ws_connected.set(false);
                state.sync_mode.set(SyncOperatingMode::Offline);
                close_active_ws();
            }));
            let _ = win
                .add_event_listener_with_callback("offline", on_offline.as_ref().unchecked_ref());
            on_offline.forget();
        }

        // Lightweight background loop: DO auto-response ping + outbox retry when online
        spawn_local(async move {
            loop {
                gloo_timers::future::TimeoutFuture::new(5_000).await;
                if let Some(auth) = state.auth.get_untracked() {
                    if browser_is_online() {
                        if !state.outbox.get_untracked().is_empty() {
                            flush_outbox(state);
                        }
                        let ws_state = ACTIVE_WS.with(|cell| {
                            if let Some(ws) = cell.borrow().as_ref() {
                                let rs = ws.ready_state();
                                if rs == web_sys::WebSocket::OPEN {
                                    let _ = ws.send_with_str("ping");
                                    return 1; // open
                                }
                                if rs == web_sys::WebSocket::CONNECTING {
                                    return 2; // connecting
                                }
                            }
                            0 // closed / missing
                        });
                        if ws_state == 0 {
                            let now_ms = js_sys::Date::now();
                            if WS_DISABLED_BY_PROXY.with(|c| *c.borrow()) {
                                // Lightweight cursor poll only when tab is visible (every 5 minutes)
                                let poll_due =
                                    LAST_POLL_MS.with(|c| now_ms - *c.borrow() >= 300_000.0);
                                if page_is_visible() && poll_due {
                                    LAST_POLL_MS.with(|c| *c.borrow_mut() = now_ms);
                                    let cur_seq = state.last_outlet_seq.get_untracked();
                                    let poll_auth = auth.clone();
                                    spawn_local(async move {
                                        if let Ok(feed) =
                                            api::pull_sync_events(&poll_auth.token, cur_seq).await
                                        {
                                            if !feed.events.is_empty() {
                                                for ev in feed.events {
                                                    apply_realtime_event(
                                                        state,
                                                        poll_auth.clone(),
                                                        ev,
                                                    );
                                                }
                                            }
                                        }
                                    });
                                }
                            } else {
                                let retry_ready = WS_NEXT_RETRY_MS.with(|c| now_ms >= *c.borrow());
                                if retry_ready {
                                    open_realtime_ws(state, auth);
                                }
                            }
                        }
                    } else {
                        state.ws_connected.set(false);
                        state.sync_mode.set(SyncOperatingMode::Offline);
                    }
                }
            }
        });
    });

    view! {
        <div class="min-h-screen flex flex-col bg-slate-50 text-slate-900">
            {move || match state.auth.get() {
                None => view! { <AuthScreen /> }.into_any(),
                Some(auth) => view! { <WorkspaceShell auth=auth /> }.into_any(),
            }}
            <ToastBanner />
            <ReceiptModal />
        </div>
    }
}

#[component]
fn ToastBanner() -> impl IntoView {
    let state = expect_context::<AppState>();
    view! {
        {move || state.toast.get().map(|(msg, is_err)| {
            let cls = if is_err {
                "pointer-events-none fixed bottom-4 right-4 z-50 max-w-md rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm font-medium text-rose-800 shadow-lg flex items-center gap-3"
            } else {
                "pointer-events-none fixed bottom-4 right-4 z-50 max-w-md rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm font-medium text-emerald-900 shadow-lg flex items-center gap-3"
            };
            view! {
                <div class=cls role="status" data-testid="toast-banner">
                    <span class="flex-1">{msg}</span>
                    <button
                        type="button"
                        class="pointer-events-auto text-xs underline opacity-75 hover:opacity-100"
                        on:click=move |_| state.toast.set(None)
                    >"Tutup"</button>
                </div>
            }
        })}
    }
}

fn app_route_is(expected: &str) -> bool {
    web_sys::window()
        .and_then(|window| window.location().pathname().ok())
        .is_some_and(|path| path.trim_end_matches('/') == expected)
}

#[component]
fn AuthScreen() -> impl IntoView {
    let state = expect_context::<AppState>();
    let from_journey = app_route_is("/app/growth")
        && web_sys::window()
            .and_then(|w| w.location().search().ok())
            .is_some_and(|query| query == "?perjalanan=1");
    let suggested = from_journey
        .then(growth::journey_plan::signup_sector)
        .flatten();
    let open_login = app_route_is("/app/masuk")
        || (app_route_is("/app/growth") && suggested.is_none())
        || app_route_is("/app/training");
    let mode_register = RwSignal::new(!open_login);
    let signup_counted = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let error_msg = RwSignal::new(Option::<String>::None);
    let info_msg = RwSignal::new(Option::<String>::None);
    let forgot_open = RwSignal::new(false);
    let reset_sent = RwSignal::new(false);
    let reset_code = RwSignal::new(String::new());
    let new_password = RwSignal::new(String::new());

    let merchant_name = RwSignal::new(String::new());
    let outlet_name = RwSignal::new("Outlet Utama".to_string());
    let sector = RwSignal::new(
        suggested
            .unwrap_or(SectorCode::FoodBeverage)
            .as_str()
            .to_string(),
    );
    let owner_name = RwSignal::new(String::new());
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let device_name = RwSignal::new("Kasir Utama".to_string());

    let on_submit = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        error_msg.set(None);
        info_msg.set(None);
        busy.set(true);

        let is_reg = mode_register.get_untracked();
        if is_reg && !signup_counted.get_untracked() {
            signup_counted.set(true);
            spawn_local(api::record_signup_start());
        }
        let req_merchant = merchant_name.get_untracked();
        let req_outlet = outlet_name.get_untracked();
        let req_sector = SectorCode::parse(&sector.get_untracked()).unwrap_or(SectorCode::Retail);
        let req_owner = owner_name.get_untracked();
        let req_email = email.get_untracked();
        let req_pw = password.get_untracked();
        let req_dev = device_name.get_untracked();

        spawn_local(async move {
            let result = if is_reg {
                api::register_merchant(&RegisterMerchantRequest {
                    merchant_name: req_merchant,
                    outlet_name: req_outlet,
                    sector: req_sector,
                    owner_name: req_owner,
                    email: req_email,
                    password: req_pw,
                    device_name: req_dev,
                    timezone: "Asia/Jakarta".into(),
                })
                .await
            } else {
                api::login_user(&LoginRequest {
                    email: req_email,
                    password: req_pw,
                    device_name: req_dev,
                })
                .await
            };

            busy.set(false);
            match result {
                Ok(auth) => {
                    if let Ok(store) = LocalStore::open().await {
                        let _ = store.save_auth(&auth).await;
                    }
                    state.auth.set(Some(auth.clone()));
                    connect_and_sync(state, auth);
                }
                Err(e) => {
                    error_msg.set(Some(e.display_message()));
                }
            }
        });
    };

    view! {
        <div class="min-h-screen flex items-center justify-center p-4 bg-slate-50">
            <div class="w-full max-w-lg rounded-2xl border border-slate-200 bg-white p-8 shadow-sm space-y-6">
                <div class="flex items-start justify-between">
                    <div>
                        <div class="flex items-center gap-2.5">
                            <span class="inline-flex h-9 w-9 items-center justify-center rounded-xl bg-teal-700 text-white font-bold text-sm">"NS"</span>
                            <div>
                                <h1 class="text-xl font-bold tracking-tight text-slate-900">"New System POS"</h1>
                                <p class="text-xs text-slate-500">"Sistem Operasi Bisnis UMKM · Offline-First Rust"</p>
                            </div>
                        </div>
                        <p class="mt-3 text-sm text-slate-600">
                            {move || state.lang.get().t(
                                "Kenali bisnismu dan mulai dari satu transaksi nyata.",
                                "Get to know your business and start with one real sale."
                            )}
                        </p>
                        <a href="/demo" class="inline-flex min-h-11 items-center text-sm font-semibold underline">
                            {move || state.lang.get().t("Coba Demo Kasir", "Try the cash register demo")}
                        </a>
                    </div>
                    <button
                        type="button"
                        class="rounded-lg border border-slate-200 px-2.5 py-1 text-xs font-semibold text-slate-600 hover:bg-slate-50"
                        on:click=move |_| {
                            let next = if state.lang.get_untracked() == Lang::Id { Lang::En } else { Lang::Id };
                            state.lang.set(next);
                        }
                    >
                        {move || if state.lang.get() == Lang::Id { "ID" } else { "EN" }}
                    </button>
                </div>

                <div class="grid grid-cols-2 rounded-xl bg-slate-100 p-1 text-sm font-medium">
                    <button
                        type="button"
                        data-testid="auth-tab-register"
                        class=move || if mode_register.get() {
                            "rounded-lg bg-white py-2 text-slate-900 shadow-xs"
                        } else {
                            "rounded-lg py-2 text-slate-600 hover:text-slate-900"
                        }
                        on:click=move |_| { mode_register.set(true); forgot_open.set(false); error_msg.set(None); info_msg.set(None); }
                    >
                        {move || state.lang.get().t("Daftar Bisnis Baru", "Register Business")}
                    </button>
                    <button
                        type="button"
                        data-testid="auth-tab-login"
                        class=move || if !mode_register.get() {
                            "rounded-lg bg-white py-2 text-slate-900 shadow-xs"
                        } else {
                            "rounded-lg py-2 text-slate-600 hover:text-slate-900"
                        }
                        on:click=move |_| { mode_register.set(false); forgot_open.set(false); error_msg.set(None); info_msg.set(None); }
                    >
                        {move || state.lang.get().t("Masuk Perangkat", "Device Sign In")}
                    </button>
                </div>

                {move || error_msg.get().map(|err| view! {
                    <div class="rounded-xl border border-rose-200 bg-rose-50 px-3.5 py-2.5 text-sm text-rose-700" data-testid="auth-error">
                        {err}
                    </div>
                })}

                {move || info_msg.get().map(|msg| view! {
                    <div class="rounded-xl border border-emerald-200 bg-emerald-50 px-3.5 py-2.5 text-sm text-emerald-800" data-testid="auth-info">
                        {msg}
                    </div>
                })}

                <Show when=move || forgot_open.get() fallback=move || view! {
                <form class="space-y-4" on:submit=on_submit>
                    {move || mode_register.get().then(|| view! {
                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                            <div>
                                <label class="block text-xs font-semibold text-slate-700 mb-1">"Nama Bisnis"</label>
                                <input
                                    type="text"
                                    required=true
                                    data-testid="input-merchant-name"
                                    placeholder="Kopi Nusantara"
                                    class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none"
                                    prop:value=move || merchant_name.get()
                                    on:input=move |ev| merchant_name.set(event_target_value(&ev))
                                />
                            </div>
                            <div>
                                <label class="block text-xs font-semibold text-slate-700 mb-1">"Nama Outlet"</label>
                                <input
                                    type="text"
                                    required=true
                                    data-testid="input-outlet-name"
                                    class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none"
                                    prop:value=move || outlet_name.get()
                                    on:input=move |ev| outlet_name.set(event_target_value(&ev))
                                />
                            </div>
                        </div>
                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                            <div>
                                <label class="block text-xs font-semibold text-slate-700 mb-1">"Sektor Usaha"</label>
                                <select
                                    data-testid="select-sector"
                                    class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm bg-white focus:border-teal-600 focus:outline-none"
                                    prop:value=move || sector.get()
                                    on:change=move |ev| sector.set(event_target_value(&ev))
                                >
                                    <option value="food_beverage">"Kuliner & F&B"</option>
                                    <option value="retail">"Retail Umum (mis. toko bangunan)"</option>
                                    <option value="minimarket">"Minimarket"</option>
                                    <option value="laundry">"Laundry"</option>
                                    <option value="carwash">"Carwash & Detailing"</option>
                                    <option value="salon">"Barbershop & Salon"</option>
                                </select>
                            </div>
                            <div>
                                <label class="block text-xs font-semibold text-slate-700 mb-1">"Nama Pemilik"</label>
                                <input
                                    type="text"
                                    required=true
                                    data-testid="input-owner-name"
                                    placeholder="Budi Santoso"
                                    class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none"
                                    prop:value=move || owner_name.get()
                                    on:input=move |ev| owner_name.set(event_target_value(&ev))
                                />
                            </div>
                        </div>
                    })}

                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                        <div>
                            <label class="block text-xs font-semibold text-slate-700 mb-1">"Email"</label>
                            <input
                                type="email"
                                required=true
                                data-testid="input-email"
                                placeholder="pemilik@usaha.id"
                                class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none"
                                prop:value=move || email.get()
                                on:input=move |ev| email.set(event_target_value(&ev))
                            />
                        </div>
                        <div>
                            <label class="block text-xs font-semibold text-slate-700 mb-1">"Kata Sandi (min. 8)"</label>
                            <input
                                type="password"
                                required=true
                                minlength="8"
                                data-testid="input-password"
                                placeholder="••••••••"
                                class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none"
                                prop:value=move || password.get()
                                on:input=move |ev| password.set(event_target_value(&ev))
                            />
                        </div>
                    </div>

                    <div>
                        <label class="block text-xs font-semibold text-slate-700 mb-1">"Nama Perangkat Ini"</label>
                        <input
                            type="text"
                            required=true
                            data-testid="input-device-name"
                            placeholder="Tablet Kasir A"
                            class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none"
                            prop:value=move || device_name.get()
                            on:input=move |ev| device_name.set(event_target_value(&ev))
                        />
                    </div>

                    <button
                        type="submit"
                        data-testid="btn-auth-submit"
                        disabled=move || busy.get()
                        class="w-full rounded-xl bg-teal-700 py-2.5 text-sm font-semibold text-white hover:bg-teal-800 disabled:opacity-50 transition"
                    >
                        {move || if busy.get() {
                            "Memproses..."
                        } else if mode_register.get() {
                            "Mulai Gunakan New System POS"
                        } else {
                            "Masuk ke Outlet"
                        }}
                    </button>

                    {move || (!mode_register.get()).then(|| view! {
                        <div class="text-center">
                            <button
                                type="button"
                                data-testid="btn-forgot-password"
                                class="text-xs font-semibold text-teal-700 hover:text-teal-900 underline"
                                on:click=move |_| {
                                    forgot_open.set(true);
                                    reset_sent.set(false);
                                    reset_code.set(String::new());
                                    new_password.set(String::new());
                                    error_msg.set(None);
                                    info_msg.set(None);
                                }
                            >
                                {move || state.lang.get().t("Lupa kata sandi?", "Forgot password?")}
                            </button>
                        </div>
                    })}
                </form>
                }>
                    <div class="space-y-4">
                        <div class="space-y-1">
                            <h2 class="text-base font-bold text-slate-900">
                                {move || state.lang.get().t("Reset Kata Sandi", "Reset Password")}
                            </h2>
                            <p class="text-xs text-slate-600">
                                {move || state.lang.get().t(
                                    "Masukkan email akun Anda. Kami akan mengirim kode verifikasi 6 digit yang berlaku 15 menit.",
                                    "Enter your account email. We will send a 6-digit verification code valid for 15 minutes."
                                )}
                            </p>
                        </div>

                        <form
                            class="space-y-3"
                            on:submit=move |ev: web_sys::SubmitEvent| {
                                ev.prevent_default();
                                error_msg.set(None);
                                info_msg.set(None);
                                busy.set(true);
                                let req_email = email.get_untracked();
                                spawn_local(async move {
                                    let res = api::forgot_password(&ForgotPasswordRequest {
                                        email: req_email,
                                    })
                                    .await;
                                    busy.set(false);
                                    match res {
                                        Ok(resp) => {
                                            reset_sent.set(true);
                                            info_msg.set(Some(resp.message));
                                        }
                                        Err(e) => error_msg.set(Some(e.display_message())),
                                    }
                                });
                            }
                        >
                            <div>
                                <label class="block text-xs font-semibold text-slate-700 mb-1">"Email Akun"</label>
                                <input
                                    type="email"
                                    required=true
                                    data-testid="input-forgot-email"
                                    placeholder="pemilik@usaha.id"
                                    class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none"
                                    prop:value=move || email.get()
                                    on:input=move |ev| email.set(event_target_value(&ev))
                                />
                            </div>
                            <button
                                type="submit"
                                data-testid="btn-send-reset-code"
                                disabled=move || busy.get()
                                class="w-full rounded-xl bg-teal-700 py-2.5 text-sm font-semibold text-white hover:bg-teal-800 disabled:opacity-50 transition"
                            >
                                {move || if busy.get() {
                                    "Mengirim kode..."
                                } else if reset_sent.get() {
                                    "Kirim ulang kode ke email"
                                } else {
                                    "Kirim kode reset ke email"
                                }}
                            </button>
                        </form>

                        <Show when=move || reset_sent.get()>
                            <form
                                class="space-y-3 border-t border-slate-200 pt-4"
                                on:submit=move |ev: web_sys::SubmitEvent| {
                                    ev.prevent_default();
                                    error_msg.set(None);
                                    info_msg.set(None);
                                    busy.set(true);
                                    let req_email = email.get_untracked();
                                    let req_code = reset_code.get_untracked();
                                    let req_pw = new_password.get_untracked();
                                    spawn_local(async move {
                                        let res = api::reset_password(&ResetPasswordRequest {
                                            email: req_email,
                                            code: req_code,
                                            new_password: req_pw,
                                        })
                                        .await;
                                        busy.set(false);
                                        match res {
                                            Ok(resp) => {
                                                forgot_open.set(false);
                                                reset_sent.set(false);
                                                reset_code.set(String::new());
                                                new_password.set(String::new());
                                                password.set(String::new());
                                                info_msg.set(Some(resp.message));
                                            }
                                            Err(e) => error_msg.set(Some(e.display_message())),
                                        }
                                    });
                                }
                            >
                                <div>
                                    <label class="block text-xs font-semibold text-slate-700 mb-1">"Kode 6 Digit dari Email"</label>
                                    <input
                                        type="text"
                                        required=true
                                        inputmode="numeric"
                                        maxlength="6"
                                        data-testid="input-reset-code"
                                        placeholder="123456"
                                        class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm font-mono tracking-widest focus:border-teal-600 focus:outline-none"
                                        prop:value=move || reset_code.get()
                                        on:input=move |ev| reset_code.set(event_target_value(&ev))
                                    />
                                </div>
                                <div>
                                    <label class="block text-xs font-semibold text-slate-700 mb-1">"Kata Sandi Baru (min. 8)"</label>
                                    <input
                                        type="password"
                                        required=true
                                        minlength="8"
                                        data-testid="input-new-password"
                                        placeholder="••••••••"
                                        class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none"
                                        prop:value=move || new_password.get()
                                        on:input=move |ev| new_password.set(event_target_value(&ev))
                                    />
                                </div>
                                <button
                                    type="submit"
                                    data-testid="btn-confirm-reset"
                                    disabled=move || busy.get()
                                    class="w-full rounded-xl bg-slate-900 py-2.5 text-sm font-semibold text-white hover:bg-slate-800 disabled:opacity-50 transition"
                                >
                                    {move || if busy.get() { "Menyimpan..." } else { "Simpan Kata Sandi Baru" }}
                                </button>
                            </form>
                        </Show>

                        <div class="text-center">
                            <button
                                type="button"
                                class="text-xs font-semibold text-slate-600 hover:text-slate-900"
                                on:click=move |_| {
                                    forgot_open.set(false);
                                    error_msg.set(None);
                                    info_msg.set(None);
                                }
                            >
                                "← Kembali ke halaman masuk"
                            </button>
                        </div>
                    </div>
                </Show>
            </div>
        </div>
    }
}

#[component]
fn WorkspaceShell(auth: AuthContextDto) -> impl IntoView {
    let state = expect_context::<AppState>();
    let profile = auth.sector.profile();
    let auth_for_sync = auth.clone();
    let can_reports = auth.role.has_permission(Permission::ReportsRead);
    let can_devices = auth.role.has_permission(Permission::DeviceManage);
    let can_shifts = auth.role.has_permission(Permission::SalesCreate);
    let can_stocktake = auth.role.has_permission(Permission::InventoryAdjust);
    let can_read_purchases = auth.role.has_permission(Permission::InventoryRead);
    let can_approve_purchases = newsystem_pos_domain::can_approve_purchase(auth.role);
    let can_read_expenses = auth.role.has_permission(Permission::FinanceRead);
    let can_growth = auth.role == Role::Owner;
    let can_bundle = auth.role.has_permission(Permission::DiscountOverride);
    let can_crm = newsystem_pos_shared_types::can_manage_customers(auth.role);
    let can_post_expenses = auth.role.has_permission(Permission::FinanceWrite);

    let on_logout = move |_| {
        if !state.outbox.get_untracked().is_empty() {
            state.notify(
                "Ada transaksi offline yang belum tersinkronisasi! Sinkronkan terlebih dahulu sebelum keluar agar data tidak hilang.",
                true,
            );
            return;
        }
        catalog_bulk::reset_drive(state, false);
        close_active_ws();
        spawn_local(async move {
            if let Ok(store) = LocalStore::open().await {
                let _ = store.clear_all_for_switch().await;
            }
            state.home.set(true);
            state.auth.set(None);
            state.shift_id.set(None);
            state.active_tab.set(ActiveTab::Sell);
            state.products.set(Vec::new());
            state.transactions.set(Vec::new());
            state.cart.set(Vec::new());
            state.discount.set(Deal::Cash(0));
            state.rate.set(1100i32);
            state.apply_ppn.set(false);
            state.order_note.set(String::new());
            state.resumed_cart.set(None);
            state.report.set(None);
        });
    };

    let menu = RwSignal::new(false);
    view! {
        <header class="desk-head">
            <div class="mx-auto max-w-7xl px-4 py-3 flex flex-wrap items-center justify-between gap-3">
                <div class="flex items-center gap-3">
                    <span class="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-teal-700 text-white font-bold text-xs">"NS"</span>
                    <div>
                        <div class="flex items-center gap-2">
                            <span class="font-bold text-slate-900 text-sm">{auth.merchant_name.clone()}</span>
                            <span class="text-slate-300">"/"</span>
                            <span class="text-sm font-medium text-slate-700">{auth.outlet_name.clone()}</span>
                            <span class="hidden sm:inline-flex rounded-full bg-slate-100 px-2 py-0.5 text-[11px] font-medium text-slate-600">
                                {profile.label_id}
                            </span>
                        </div>
                        <div class="text-[11px] text-slate-500 flex items-center gap-2">
                            <span>{auth.user_name.clone()}</span>
                            <span>"·"</span>
                            <span class="uppercase font-semibold">{auth.role.as_str()}</span>
                            <span>"·"</span>
                            <span>{auth.device_name.clone()}</span>
                        </div>
                    </div>
                </div>

                <div class="flex flex-wrap items-center gap-2">
                    // Non-color-only Synchronization Status Badge
                    {move || {
                        let mode = state.sync_mode.get();
                        let pending = state.outbox.get().len();
                        let peers = state.connected_peers.get();
                        let (badge_cls, icon, label) = match mode {
                            SyncOperatingMode::Offline => (
                                "bg-amber-50 border-amber-300 text-amber-900",
                                "OFFLINE",
                                state.lang.get().t("Offline · Mode Lokal", "Offline · Local Mode"),
                            ),
                            SyncOperatingMode::Syncing => (
                                "bg-sky-50 border-sky-300 text-sky-900",
                                "SYNC",
                                state.lang.get().t("Menyinkronkan...", "Syncing..."),
                            ),
                            SyncOperatingMode::CapacityLimited => (
                                "bg-rose-50 border-rose-300 text-rose-900",
                                "LIMIT",
                                state.lang.get().t("Kapasitas Terbatas", "Capacity Limited"),
                            ),
                            _ => (
                                "bg-emerald-50 border-emerald-300 text-emerald-900",
                                "LIVE",
                                state.lang.get().t("Online · Cloud", "Online · Cloud"),
                            ),
                        };
                        view! {
                            <div
                                data-testid="sync-status-badge"
                                class=format!("inline-flex items-center gap-2 rounded-full border px-3 py-1 text-xs font-semibold {badge_cls}")
                            >
                                <span class="rounded bg-white/80 px-1.5 py-0.5 text-[10px] font-bold tracking-wider">{icon}</span>
                                <span>{label}</span>
                                {if mode == SyncOperatingMode::CloudConnected && peers > 0 {
                                    Some(view! { <span class="text-[11px] opacity-80 tabular-nums">{format!("· {peers} dev")}</span> })
                                } else {
                                    None
                                }}

                            </div>
                            {(pending > 0).then(|| view! {
                                <button
                                    type="button"
                                    data-testid="outbox-pending-badge"
                                    class="inline-flex items-center gap-1.5 rounded-full border border-orange-300 bg-orange-50 px-3 py-1 text-xs font-semibold text-orange-900 hover:bg-orange-100"
                                    on:click=move |_| flush_outbox(state)
                                >
                                    <span class="tabular-nums">{format!("{pending} menunggu sync")}</span>
                                </button>
                            })}
                        }
                    }}

                    <button
                        type="button"
                        data-testid="btn-manual-sync"
                        class="rounded-lg border border-slate-200 px-2.5 py-1.5 text-xs font-semibold text-slate-700 hover:bg-slate-100"
                        on:click={
                            let auth_c = auth_for_sync.clone();
                            move |_| connect_and_sync(state, auth_c.clone())
                        }
                    >
                        {move || state.lang.get().t("Sinkronkan", "Sync")}
                    </button>

                    <button
                        type="button"
                        class="rounded-lg border border-slate-200 px-2.5 py-1.5 text-xs font-semibold text-slate-600 hover:bg-slate-100"
                        on:click=move |_| {
                            let next = if state.lang.get_untracked() == Lang::Id { Lang::En } else { Lang::Id };
                            state.lang.set(next);
                            spawn_local(async move {
                                if let Ok(s) = LocalStore::open().await {
                                    let _ = s.save_lang(next.code()).await;
                                }
                            });
                        }
                    >
                        {move || if state.lang.get() == Lang::Id { "ID" } else { "EN" }}
                    </button>

                    <button
                        type="button"
                        data-testid="btn-logout"
                        class="rounded-lg border border-slate-200 px-2.5 py-1.5 text-xs font-semibold text-slate-600 hover:bg-rose-50 hover:text-rose-700 hover:border-rose-200"
                        on:click=on_logout
                    >
                        {move || state.lang.get().t("Keluar", "Sign Out")}
                    </button>
                </div>
            </div>

            <div class="phone-dock">
                {can_growth.then(|| view!{
                    <button aria-pressed=move || (state.active_tab.get()==ActiveTab::Sell && state.home.get()).to_string()
                        on:click=move |_|{
                            state.home.set(true);
                            if state.active_tab.get_untracked()!=ActiveTab::Sell {state.active_tab.set(ActiveTab::Sell);}
                            if let Some(auth) = state.auth.get_untracked() {
                                if browser_is_online() {
                                    refresh_cloud_views(state, auth);
                                }
                            }
                            if let Some(w)=web_sys::window(){w.scroll_to_with_x_and_y(0.,0.);}
                            menu.set(false);
                        }>"Beranda"</button>
                })}
                <button aria-pressed=move || (state.active_tab.get()==ActiveTab::Sell && (!can_growth || !state.home.get())).to_string()
                    on:click=move |_| {
                        menu.set(false);
                        state.home.set(false);
                        if state.active_tab.get_untracked()!=ActiveTab::Sell {state.active_tab.set(ActiveTab::Sell);}
                        if let Some(w)=web_sys::window(){w.scroll_to_with_x_and_y(0.,0.);}
                    }>"Kasir"</button>
                <button aria-pressed=move || (state.active_tab.get()==ActiveTab::Catalog).to_string()
                    on:click=move |_| {
                        menu.set(false);
                        if state.active_tab.get_untracked()!=ActiveTab::Catalog {state.active_tab.set(ActiveTab::Catalog);}
                        if let Some(auth) = state.auth.get_untracked() {
                            if browser_is_online() {
                                refresh_cloud_views(state, auth);
                            }
                        }
                        if let Some(w)=web_sys::window(){w.scroll_to_with_x_and_y(0.,0.);}
                    }>"Produk"</button>
            <button class="desk-toggle" aria-expanded=move || menu.get().to_string()
                on:click=move |_| menu.update(|open| *open = !*open)>
                {move || if menu.get() { "× Tutup" } else { "☰  Menu" }}
            </button>
            </div>
            <nav class="desk-nav" class:expanded=move || menu.get() on:click=move |_| {
                menu.set(false);
                if let Some(w) = web_sys::window() { w.scroll_to_with_x_and_y(0.,0.); }
            }>
                <strong>"New System POS"</strong>
                {can_growth.then(||view!{
                    <button class="text-sm" on:click=move |_|{
                        state.home.set(true);
                        state.active_tab.set(ActiveTab::Sell);
                        if let Some(auth) = state.auth.get_untracked() {
                            if browser_is_online() {
                                refresh_cloud_views(state, auth);
                            }
                        }
                    }>"Beranda"</button>
                })}
                <small>"Sehari-hari"</small>
                <NavTab tab=ActiveTab::Sell testid="tab-sell" label_id="Kasir" label_en="Cashier (Sell)" />
                <NavTab tab=ActiveTab::Catalog testid="tab-catalog" label_id="Produk & Stok" label_en="Catalog & Stock" />
                {can_bundle.then(||view!{<NavTab tab=ActiveTab::Bundles testid="tab-bundles" label_id="Paket & Bundling" label_en="Bundles" />})}
                {can_read_purchases.then(||view!{<NavTab tab=ActiveTab::Purchases testid="tab-purchases" label_id="Pembelian" label_en="Purchases" />})}
                {can_crm.then(||view!{<NavTab tab=ActiveTab::Customers testid="tab-customers" label_id="Pelanggan" label_en="Customers" />})}
                <NavTab tab=ActiveTab::Transactions testid="tab-transactions" label_id="Transaksi" label_en="Transactions & Outbox" />
                {can_reports.then(||view!{<NavTab tab=ActiveTab::Reports testid="tab-reports" label_id="Keuangan" label_en="Overview & Finance" />})}
                <details class="nav-more" data-testid="nav-more">
                <summary on:click=move |ev|ev.stop_propagation()>"Menu lainnya"</summary>
                {can_shifts.then(||view!{<NavTab tab=ActiveTab::Shifts testid="tab-shifts" label_id="Shift Kasir" label_en="Cashier shifts" />})}
                {can_stocktake.then(||view!{<NavTab tab=ActiveTab::Stocktake testid="tab-stocktake" label_id="Stok Opname" label_en="Stocktake" />})}
                {can_stocktake.then(||view!{<NavTab tab=ActiveTab::Suppliers testid="tab-suppliers" label_id="Pemasok" label_en="Suppliers" />})}
                {can_read_expenses.then(||view!{<NavTab tab=ActiveTab::Expenses testid="tab-expenses" label_id="Biaya Operasional" label_en="Operating Expenses" />})}
                {can_read_expenses.then(||view!{<NavTab tab=ActiveTab::Payables testid="tab-supplier-payables" label_id="Utang Pemasok" label_en="Supplier Payables" />})}
                <small>"Pengembangan"</small>
                {can_growth.then(|| view! {
                    <NavTab tab=ActiveTab::Growth testid="tab-growth" label_id="Level Up" label_en="Growth" />
                    <NavTab tab=ActiveTab::Partnership testid="tab-partnership" label_id="Kemitraan" label_en="Partnership" />
                })}
                {can_devices.then(|| view! {
                    <NavTab tab=ActiveTab::Devices testid="tab-devices" label_id="Perangkat & Tim" label_en="Devices & Team" />
                })}
                <NavTab tab=ActiveTab::Training testid="tab-training" label_id="Belajar UMKM" label_en="Training" />
                <NavTab tab=ActiveTab::ConnectAi testid="tab-connect-ai" label_id="Hubungkan AI" label_en="Connect Your AI" />
                </details>
                <div class="ml-auto hidden md:block text-[11px] text-slate-400 py-2 whitespace-nowrap tabular-nums">
                    {move || match state.last_sync_at.get() {
                        Some(ts) => format!("Sync terakhir: {}", format_wib_timestamp(&ts)),
                        None => "Belum tersinkronisasi".to_string(),
                    }}
                </div>
            </nav>
        </header>

        <main class="desk-main flex-1">
            <Show when=move ||can_growth && state.home.get() && state.active_tab.get()==ActiveTab::Sell>
                <home::OwnerHome/>
            </Show>
            <div class="desk-banner">
                <h1>{move || match state.active_tab.get() {
                    ActiveTab::Sell => "Kasir",
                    ActiveTab::Shifts => "Shift kasir",
                    ActiveTab::Bundles => "Paket & Bundling",
                    ActiveTab::Catalog => "Produk & stok",
                    ActiveTab::Stocktake => "Stok opname",
                    ActiveTab::Suppliers => "Pemasok",
                    ActiveTab::Purchases => "Pembelian",
                    ActiveTab::Transactions => "Transaksi",
                    ActiveTab::Reports => "Keuangan",
                    ActiveTab::Expenses => "Biaya operasional",
                    ActiveTab::Customers => "Pelanggan",
                    ActiveTab::Growth => "Naik kelas",
                    ActiveTab::Training => "Belajar UMKM",
                    ActiveTab::Partnership => "Kemitraan",
                    ActiveTab::Payables => "Utang pemasok",
                    ActiveTab::Devices => "Perangkat & tim",
                    ActiveTab::ConnectAi => "Hubungkan AI",
                }}</h1>
                {move || match state.active_tab.get() {
                    ActiveTab::Sell => view! {
                        <button on:click=move |_| state.active_tab.set(ActiveTab::Catalog)>
                            {move || format!("{} produk  ·  Cek stok →", state.products.get().len())}
                        </button>
                    }.into_any(),
                    ActiveTab::Catalog => view! {
                        <button on:click=move |_| state.active_tab.set(ActiveTab::Sell)>"Buka kasir →"</button>
                    }.into_any(),
                    _ if can_growth && state.active_tab.get() != ActiveTab::Growth => view! {
                        <button on:click=move |_| state.active_tab.set(ActiveTab::Growth)>"Lihat target usaha →"</button>
                    }.into_any(),
                    _ => ().into_any(),
                }}
            </div>
            {move || match state.active_tab.get() {
                ActiveTab::Sell => view! { <CashierView /> }.into_any(),
                ActiveTab::Shifts => view! { <CashierShiftsView /> }.into_any(),
                ActiveTab::Bundles if can_bundle => view! { <promo::Bundles app=state /> }.into_any(),
                ActiveTab::Catalog => view! { <CatalogInventoryView /> }.into_any(),
                ActiveTab::Stocktake => view! { <StocktakeView /> }.into_any(),
                ActiveTab::Suppliers => view! { <SuppliersView /> }.into_any(),
                ActiveTab::Purchases => view! { <PurchasesView can_edit=can_stocktake can_approve=can_approve_purchases /> }.into_any(),
                ActiveTab::Transactions => view! { <TransactionsView /> }.into_any(),
                ActiveTab::Reports => view! { <OwnerFinanceView /> }.into_any(),
                ActiveTab::Expenses => view! { <ExpensesView can_edit=can_post_expenses /> }.into_any(),
                ActiveTab::Customers if can_crm => view! { <crm::CustomersView /> }.into_any(),
                ActiveTab::Bundles | ActiveTab::Customers => view! { <CashierView /> }.into_any(),
                ActiveTab::Growth if can_growth => view! { <GrowthView /> }.into_any(),
                ActiveTab::Growth => view! { <CashierView /> }.into_any(),
                ActiveTab::Partnership if can_growth => view! { <partnership::PartnershipView /> }.into_any(),
                ActiveTab::Partnership => view! { <CashierView /> }.into_any(),
                ActiveTab::Training => view! { <training::TeamTrainingView /> }.into_any(),
                ActiveTab::Payables => view! { <SupplierPayablesView can_write=can_post_expenses /> }.into_any(),
                ActiveTab::Devices => view! { <DevicesView /> }.into_any(),
                ActiveTab::ConnectAi => view! { <ConnectAiView /> }.into_any(),
            }}
        </main>
    }
}

#[component]
fn NavTab(
    tab: ActiveTab,
    testid: &'static str,
    label_id: &'static str,
    label_en: &'static str,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    view! {
        <button
            type="button"
            data-testid=testid
            class=move || if state.active_tab.get() == tab {
                "border-b-2 border-teal-700 px-3 py-2.5 text-sm font-semibold text-teal-800 whitespace-nowrap"
            } else {
                "border-b-2 border-transparent px-3 py-2.5 text-sm font-medium text-slate-600 hover:text-slate-900 whitespace-nowrap"
            }
            on:click=move |_| {
                state.home.set(false);
                state.active_tab.set(tab);
                if tab.uses_cloud_views() {
                    if let Some(auth) = state.auth.get_untracked() {
                        if browser_is_online() {
                            refresh_cloud_views(state, auth);
                        }
                    }
                }
            }
        >
            {move || state.lang.get().t(label_id, label_en)}
        </button>
    }
}

// ============================================================================
// A. Cashier Workspace (Offline-First Fast POS)
// ============================================================================

fn matches_product(p: &ProductDto, q: &str) -> bool {
    q.is_empty()
        || p.name.to_lowercase().contains(q)
        || p.sku.to_lowercase().contains(q)
        || p.brand
            .as_deref()
            .is_some_and(|v| v.to_lowercase().contains(q))
        || p.item_code
            .as_deref()
            .is_some_and(|v| v.to_lowercase().contains(q))
        || p.category.to_lowercase().contains(q)
        || p.barcode
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains(q)
}

#[component]
fn CashierView() -> impl IntoView {
    let state = expect_context::<AppState>();
    let search_q = RwSignal::new(String::new());
    let apply_ppn = state.apply_ppn;
    let discount = state.discount;
    let rate = state.rate;
    let order_note = state.order_note;
    let can_discount = state
        .auth
        .get_untracked()
        .is_some_and(|a| a.role.has_permission(Permission::DiscountOverride));
    let cash_input = RwSignal::new(String::new());
    let checkout_busy = RwSignal::new(false);
    let sale_member = RwSignal::new(None::<CustomerMembership>);
    let member_code = RwSignal::new(String::new());
    let member_status = RwSignal::new(String::new());
    let member_search_busy = RwSignal::new(false);
    let bank = BankCheckout::new();
    let can_record_bank = state
        .auth
        .get_untracked()
        .is_some_and(|auth| auth.role.has_permission(Permission::ManualBankPayment));
    let can_sell = state
        .auth
        .get_untracked()
        .is_some_and(|auth| auth.role.has_permission(Permission::SalesCreate));
    let held = HeldCarts::new(state, checkout_busy, cash_input, bank.confirmed);
    if can_sell {
        Effect::new(move |_| held.reload());
    }

    let filtered_products = Memo::new(move |_| {
        let q = search_q.get().trim().to_lowercase();
        state
            .products
            .get()
            .into_iter()
            .filter(|p| matches_product(p, &q))
            .collect::<Vec<_>>()
    });

    let cart_totals = Memo::new(move |_| {
        let items = state.cart.get();
        let mut sub = MoneyIdr::ZERO;
        for c in &items {
            if let Ok(line) = QuantityMilli(c.quantity_milli).line_total(MoneyIdr(c.unit_price_idr))
            {
                sub = sub.checked_add(line).unwrap_or(sub);
            }
        }
        let tax_bps = if apply_ppn.get() { rate.get() } else { 0 };
        let net = MoneyIdr(sub.0 - discount.get().amount(&items, sub.0));
        let tax = net.apply_bps(tax_bps).unwrap_or(MoneyIdr::ZERO);
        let grand = net.checked_add(tax).unwrap_or(net);
        (sub, tax, grand, tax_bps)
    });

    let savings = Memo::new(move |_| {
        discount
            .get()
            .amount(&state.cart.get(), cart_totals.get().0 .0)
    });
    Effect::new(move |_| {
        if state.cart.with(|c| c.is_empty()) {
            discount.set(Deal::Cash(0))
        }
    });
    let cash_due = Memo::new(move |_| bank.cash_due(cart_totals.get().2 .0));
    let offline = Signal::derive(move || state.sync_mode.get() == SyncOperatingMode::Offline);
    Effect::new(move |_| {
        if state.cart.with(Vec::is_empty) {
            bank.clear();
        }
    });

    let add_to_cart = move |p: ProductDto| {
        if checkout_busy.get_untracked() {
            return;
        }
        state.cart.update(|items| {
            if let Some(existing) = items.iter_mut().find(|c| c.product_id == p.id) {
                existing.quantity_milli += 1_000;
            } else {
                items.push(CartItem::from_product(p, 1_000));
            }
        });
    };

    Effect::new(move || {
        let _ = cart_totals.get();
        bank.confirmed.set(false);
    });
    let complete_cash_sale = move |_| {
        if checkout_busy.get_untracked() || member_search_busy.get_untracked() || !can_sell {
            return;
        }
        let Some(auth) = state.auth.get_untracked() else {
            return;
        };
        let cart_items = state.cart.get_untracked();
        if cart_items.is_empty() {
            state.notify("Keranjang masih kosong", true);
            return;
        }
        if matches!(discount.get_untracked(), Deal::Code(_)) && savings.get_untracked() == 0 {
            state.notify(
                "Syarat promo tidak terpenuhi. Batalkan promo atau lengkapi keranjang.",
                true,
            );
            return;
        }
        let (_, _, grand, tax_bps) = cart_totals.get_untracked();
        let bank_tender = match bank.selection(grand.0) {
            Ok(selection) => selection,
            Err(message) => {
                state.notify(message, true);
                return;
            }
        };
        let required_cash =
            MoneyIdr(grand.0 - bank_tender.as_ref().map_or(0, |tender| tender.amount_idr));
        let raw = if bank_tender
            .as_ref()
            .is_some_and(|t| t.full_method.is_some())
        {
            String::new()
        } else {
            cash_input.get_untracked()
        };
        let tendered = if raw.trim().is_empty() {
            required_cash.0
        } else if let Ok(n) = raw.trim().replace('.', "").parse::<i64>() {
            n
        } else {
            state.notify("Masukkan rupiah bulat", true);
            return;
        };
        if tendered < required_cash.0 {
            state.notify(
                format!(
                    "Uang tunai kurang: perlu {}, diterima {}",
                    required_cash.format_idr(),
                    MoneyIdr(tendered).format_idr()
                ),
                true,
            );
            return;
        }

        checkout_busy.set(true);
        let resumed = state.resumed_cart.get_untracked().map(|cart| cart.version);
        let tx_id = resumed
            .as_ref()
            .map_or_else(new_uuid_v7, |version| version.id.clone());
        let idempotency_key = tx_id.clone();
        let client_ts = now_utc_rfc3339();
        let is_online = browser_is_online();
        let cmd = PushCashSaleCommand {
            transaction_id: tx_id.clone(),
            idempotency_key: idempotency_key.clone(),
            client_created_at: client_ts.clone(),
            cashier_shift_id: state.shift_id.get_untracked(),
            customer_id: sale_member.get_untracked().map(|member| member.customer_id),
            held_cart_id: resumed.as_ref().map(|version| version.id.clone()),
            was_offline: !is_online,
            items: cart_items.iter().map(CartItem::sale_line).collect(),
            order_discount_idr: savings.get_untracked(),
            tax_bps,
            cash_tendered_idr: tendered,
            bank_tender,
            note: Some(order_note.get_untracked()).filter(|v| !v.is_empty()),
        };

        let catalog_snapshot = state.products.get_untracked();
        let quote = match price_cash_sale(&cmd, auth.role, |pid| {
            catalog_snapshot
                .iter()
                .find(|p| p.id == pid)
                .map(|p| CatalogItemSnapshot {
                    id: p.id.clone(),
                    sku: p.sku.clone(),
                    name: p.name.clone(),
                    unit: p.unit.clone(),
                    price_idr: MoneyIdr(p.price_idr),
                    cost_idr: MoneyIdr(p.cost_idr),
                    active: p.active,
                })
        }) {
            Ok(q) => q,
            Err(e) => {
                checkout_busy.set(false);
                state.notify(e.to_string(), true);
                return;
            }
        };

        spawn_local(async move {
            let Ok(store) = LocalStore::open().await else {
                checkout_busy.set(false);
                state.notify("Gagal membuka penyimpanan lokal IndexedDB", true);
                return;
            };
            // A prepaid balance is single-use. Do not display a paid local preview
            // or enqueue another redemption until the server confirms it.
            if cmd
                .bank_tender
                .as_ref()
                .is_some_and(|b| b.reference.to_ascii_uppercase().starts_with("NS:"))
            {
                let result = api::push_cash_sale(&auth.token, &cmd).await;
                if !state
                    .auth
                    .try_get_untracked()
                    .flatten()
                    .is_some_and(|a| a.token == auth.token)
                {
                    return;
                }
                let _ = checkout_busy.try_set(false);
                match result {
                    Ok(saved) => {
                        if store.acknowledge_sale(&saved.transaction).await.is_err() {
                            state.notify(
                                "Pelunasan tercatat di server. Sinkronkan ulang perangkat.",
                                true,
                            );
                        }
                        state.cart.set(Vec::new());
                        let _ = discount.try_set(Deal::Cash(0));
                        let _ = order_note.try_set(String::new());
                        let _ = cash_input.try_set(String::new());
                        let _ = sale_member.try_set(None);
                        let _ = member_code.try_set(String::new());
                        let _ = member_status.try_set(String::new());
                        state.receipt_modal.set(Some(saved.transaction));
                        refresh_cloud_views(state, auth);
                    }
                    Err(error) => state.notify(
                        format!(
                            "{} Periksa riwayat transaksi dan saldo DP sebelum mencoba lagi.",
                            error.display_message()
                        ),
                        true,
                    ),
                }
                return;
            }
            let local_seq = store.next_local_seq().await.unwrap_or(1);
            let local_receipt = SaleTransactionDto {
                id: tx_id.clone(),
                receipt_number: format!("LOKAL-{local_seq:04}"),
                merchant_id: auth.merchant_id.clone(),
                outlet_id: auth.outlet_id.clone(),
                device_id: auth.device_id.clone(),
                cashier_user_id: auth.user_id.clone(),
                idempotency_key: idempotency_key.clone(),
                held_cart_id: cmd.held_cart_id.clone(),
                status: "COMPLETED".into(),
                sync_state: OfflineTxState::PendingCloudSync,
                payment_method: if quote.bank_tender.is_some() {
                    quote
                        .bank_tender
                        .as_ref()
                        .and_then(|t| t.full_method)
                        .unwrap_or(PaymentMethod::Split)
                } else {
                    PaymentMethod::Cash
                },
                payment_verification: if quote.bank_tender.is_some() {
                    PaymentVerificationState::ManuallyConfirmed
                } else {
                    PaymentVerificationState::PaidVerified
                },
                bank_tender: quote.bank_tender.clone(),
                bank_refund_reference: None,
                subtotal_idr: quote.subtotal_idr.0,
                discount_idr: quote.discount_idr.0,
                tax_idr: quote.tax_idr.0,
                grand_total_idr: quote.grand_total_idr.0,
                total_cogs_idr: quote.total_cogs_idr.0,
                gross_profit_idr: quote.gross_profit_idr.0,
                cash_tendered_idr: quote.cash_tendered_idr.0,
                change_idr: quote.change_idr.0,
                was_offline: !is_online,
                reconciliation_required: false,
                note: cmd.note.clone(),
                client_created_at: client_ts.clone(),
                accepted_at: client_ts.clone(),
                outlet_seq: 0,
                items: quote.items.clone(),
            };

            let outbox_record = OutboxRecord {
                id: tx_id.clone(),
                idempotency_key: idempotency_key.clone(),
                local_seq,
                state: OfflineTxState::PendingCloudSync,
                command: cmd.clone(),
                local_receipt_preview: local_receipt.clone(),
                retry_count: 0,
                last_error: None,
                created_at: client_ts.clone(),
                updated_at: client_ts.clone(),
            };

            // MANDATORY DURABILITY RULE: Persist to IndexedDB BEFORE acknowledging local completion!
            let stored = if let Some(version) = resumed.as_ref() {
                store.record_held_sale(&auth, version, &outbox_record).await
            } else {
                store.record_local_sale(&outbox_record).await
            };
            if let Err(e) = stored {
                checkout_busy.set(false);
                held.reload();
                state.notify(format!("Gagal menyimpan transaksi ke lokal: {e}"), true);
                return;
            }

            // Update local product stock estimates immediately in IndexedDB & UI
            let mut prods = store.list_products().await.unwrap_or_default();
            for line in &cmd.items {
                if let Some(p) = prods.iter_mut().find(|p| p.id == line.product_id) {
                    if !p.is_service {
                        p.stock_milli -= line.quantity_milli;
                    }
                    let _ = store.upsert_product(p).await;
                }
            }
            state.products.set(prods);
            if let Ok(ob) = store.list_outbox().await {
                state.outbox.set(ob);
            }
            if let Ok(txs) = store.list_transactions().await {
                state.transactions.set(txs);
            }

            // Clear cart & display printable receipt immediately
            state.cart.set(Vec::new());
            let _ = discount.try_set(Deal::Cash(0));
            let _ = order_note.try_set(String::new());
            if resumed.is_some() {
                state.resumed_cart.set(None);
                apply_ppn.set(false);
                held.reload();
            }
            cash_input.set(String::new());
            let _ = sale_member.try_set(None);
            let _ = member_code.try_set(String::new());
            let _ = member_status.try_set(String::new());
            state.receipt_modal.set(Some(local_receipt));
            checkout_busy.set(false);

            if is_online {
                flush_outbox(state);
            } else {
                state.sync_mode.set(SyncOperatingMode::Offline);
                state.notify(
                    "Transaksi tunai tersimpan lokal (Offline). Akan tersinkronisasi otomatis saat internet kembali.",
                    false,
                );
            }
        });
    };

    view! {
        <div class="grid grid-cols-1 lg:grid-cols-12 gap-4">
            // Left: Fast Product Search & Catalog Grid
            <section class="lg:col-span-7 xl:col-span-8 space-y-3">
                {can_discount.then(||view!{<button class="rounded-lg bg-teal-50 px-4 py-3 font-semibold text-teal-800" disabled=move ||checkout_busy.get() on:click=move |_|state.active_tab.set(ActiveTab::Bundles)>"Paket & Bundling →"</button>})}
                <orders::Orders note=order_note busy=checkout_busy cash=cash_input discount=savings taxed=apply_ppn member= sale_member />
                <Show when=move || state.auth.get().is_some_and(|auth| auth.role.has_permission(Permission::SalesCreate))>
                    <button type="button" class="rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm font-medium text-teal-800"
                        on:click=move |_| state.active_tab.set(ActiveTab::Shifts)>
                        {move || if state.shift_id.get().is_some() {
                            state.lang.get().t("Shift aktif", "Active shift")
                        } else {
                            state.lang.get().t("Buka shift", "Open a shift")
                        }}
                    </button>
                </Show>
                <div class="flex items-center gap-2">
                    <input
                        type="search"
                        data-testid="input-pos-search"
                        placeholder="Cari produk atau barcode"
                        on:keydown=move |ev|{
                            if ev.key()!="Enter" {return;}
                            ev.prevent_default();
                            let code=search_q.get_untracked().trim().to_string();
                            if code.is_empty(){return;}
                            let mut matched=state.products.get_untracked().into_iter().filter(|p|p.active && (p.sku.eq_ignore_ascii_case(&code)||p.barcode.as_deref()==Some(code.as_str())));
                            if let (Some(item),None)=(matched.next(),matched.next()){add_to_cart(item);search_q.set(String::new());}
                            else{state.notify("Kode tidak unik atau tidak ditemukan. Pilih produk secara manual.",true);}
                        }
                        class="w-full rounded-xl border border-slate-300 bg-white px-4 py-2.5 text-sm shadow-2xs focus:border-teal-600 focus:outline-none"
                        prop:value=move || search_q.get()
                        on:input=move |ev| search_q.set(event_target_value(&ev))
                    />
                    <button class="scan-code" type="button" data-scan="barcode">"Scan"</button>
                </div>

                {move || {
                    let list = filtered_products.get();
                    if list.is_empty() {
                        view! {
                            <div class="rounded-2xl border border-dashed border-slate-300 bg-white p-10 text-center space-y-2">
                                <p class="text-sm font-semibold text-slate-700">
                                    {if state.products.get().is_empty() { "Belum ada produk di katalog lokal" } else { "Produk tidak ditemukan" }}
                                </p>
                                {(state.products.get().is_empty()
                                    && state.auth.get().is_some_and(|auth| auth.role.has_permission(Permission::CatalogWrite)))
                                    .then(|| view! {
                                        <button type="button" class="min-h-11 rounded-lg border border-slate-200 bg-white px-3 text-sm font-semibold"
                                            on:click=move |_| state.active_tab.set(ActiveTab::Catalog)>
                                            "Tambahkan produk pertama"
                                        </button>
                                    })}
                                {state.products.get().is_empty().then(|| view! {
                                    <p class="text-xs text-slate-500">"Muat katalog saat tersambung untuk mulai bertransaksi."</p>
                                })}
                            </div>
                        }.into_any()
                    } else {
                        view! {
                            <div class="grid grid-cols-2 sm:grid-cols-3 gap-3" data-testid="pos-product-grid">
                                <For
                                    each=move || filtered_products.get()
                                    key=|p| format!("{}-{}-{}", p.id, p.stock_milli, p.version)
                                    children=move |p| {
                                        let p_click = p.clone();
                                        let low = !p.is_service && p.stock_milli <= p.min_stock_milli;
                                        let neg = p.stock_milli < 0;
                                        let stock_cls = if neg {
                                            "bg-rose-100 text-rose-800"
                                        } else if low {
                                            "bg-amber-100 text-amber-800"
                                        } else {
                                            "bg-slate-100 text-slate-700"
                                        };
                                        view! {
                                            <button
                                                type="button"
                                                data-testid=format!("product-card-{}", p.sku)
                                                class="group text-left rounded-2xl border border-slate-200 bg-white p-4 shadow-2xs hover:border-teal-600 hover:shadow-xs transition flex flex-col justify-between min-h-[116px]"
                                                on:click=move |_| add_to_cart(p_click.clone())
                                            >
                                                {p.has_photo.then(||view!{<Picture id=p.id.clone()/>})}
                                                <div>
                                                    <div class="flex items-center justify-between gap-2">
                                                        <span class="text-[11px] text-slate-500">{p.brand.clone().map(|brand| format!("{brand} · {}", p.sku)).unwrap_or_else(|| p.sku.clone())}</span>
                                                        <span
                                                            data-testid=format!("product-stock-{}", p.sku)
                                                            class=format!("rounded-md px-1.5 py-0.5 text-[11px] font-semibold tabular-nums {stock_cls}")
                                                        >
                                                            {if p.is_service {format!("Per {}",p.unit)}else{format!("Stok: {} {}", QuantityMilli(p.stock_milli).format_display(), p.unit)}}
                                                        </span>
                                                    </div>
                                                    <h3 class="mt-1.5 text-sm font-semibold text-slate-900 group-hover:text-teal-800 line-clamp-2">
                                                        {p.name.clone()}
                                                    </h3>
                                                </div>
                                                <div class="mt-3 flex items-baseline justify-between">
                                                    <span class="text-base font-bold text-slate-900 tabular-nums">
                                                        {MoneyIdr(p.price_idr).format_idr()}
                                                    </span>
                                                    <span class="text-[11px] text-teal-700 font-semibold">"+ Tambah"</span>
                                                </div>
                                            </button>
                                        }
                                    }
                                />
                            </div>
                        }.into_any()
                    }
                }}
            </section>

            // Right: Cart & Cash Checkout Panel
            <button class="phone-cart" data-testid="phone-cart"
                on:click=move |_| {
                    if let Some(panel) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("cash-panel")) {
                        panel.scroll_into_view();
                    }
                }>
                <span>"Keranjang →"</span>
                <span>{move || cart_totals.get().2.format_idr()}</span>
            </button>
            <aside id="cash-panel" class="lg:col-span-5 xl:col-span-4 rounded-2xl border border-slate-200 bg-white p-4 shadow-2xs flex flex-col justify-between space-y-4">
                <div class="space-y-3">
                    <div class="flex items-center justify-between border-b border-slate-100 pb-2">
                        <h2 class="text-sm font-bold text-slate-900">"Keranjang Transaksi"</h2>
                        <button
                            type="button"
                            class="text-xs text-slate-500 hover:text-rose-600"
                            disabled=move || checkout_busy.get() || bank.confirmed.get()
                            on:click=move |_| {
                                state.cart.set(Vec::new());
                                discount.set(Deal::Cash(0));
                                order_note.set(String::new());
                                cash_input.set(String::new());
                                sale_member.set(None);
                                member_code.set(String::new());
                                if state.resumed_cart.with_untracked(Option::is_some) {
                                    state.resumed_cart.set(None);
                                    apply_ppn.set(false);
                                }
                            }
                        >"Kosongkan"</button>
                    </div>

                    {move || {
                        let items = state.cart.get();
                        if items.is_empty() {
                            view! {
                                <div class="py-10 text-center text-xs text-slate-400">
                                    "Pilih produk untuk menambahkannya ke keranjang."
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="divide-y divide-slate-100 max-h-72 overflow-y-auto" data-testid="pos-cart-items">
                                    <For
                                        each=move || state.cart.get()
                                        key=|c| format!("{}-{}", c.product_id, c.quantity_milli)
                                        children=move |c| {
                                            let pid_qty=c.product_id.clone();
                                            let pid_dec = c.product_id.clone();
                                            let pid_inc = c.product_id.clone();
                                            let line_total = QuantityMilli(c.quantity_milli)
                                                .line_total(MoneyIdr(c.unit_price_idr))
                                                .unwrap_or(MoneyIdr::ZERO);
                                            view! {
                                                <div class="py-2.5 flex items-center justify-between gap-2">
                                                    <div class="min-w-0">
                                                        <p class="text-sm font-medium text-slate-900 truncate">{c.name.clone()}</p>
                                                        <p class="text-xs text-slate-500 tabular-nums">
                                                            {format!("{} × {}", QuantityMilli(c.quantity_milli).format_display(), MoneyIdr(c.unit_price_idr).format_idr())}
                                                        </p>
                                                    </div>
                                                    <div class="flex items-center gap-1.5">
                                                        <button
                                                            type="button"
                                                            class="h-7 w-7 rounded-lg border border-slate-200 text-sm font-bold hover:bg-slate-100"
                                                            disabled=move || checkout_busy.get()
                                                            on:click=move |_| {
                                                                state.cart.update(|v| {
                                                                    if let Some(item) = v.iter_mut().find(|x| x.product_id == pid_dec) {
                                                                        item.quantity_milli -= 1_000;
                                                                    }
                                                                    v.retain(|x| x.quantity_milli > 0);
                                                                });
                                                            }
                                                        >"-"</button>
                                                        <input aria-label="Jumlah" class="qty-field border rounded-lg text-center" inputmode="decimal" maxlength="10"
                                                            prop:value=(c.quantity_milli as f64/1000.).to_string()
                                                            on:change=move |ev|{
                                                                let raw=event_target_value(&ev).replace(',',".");
                                                                if let Some(q)=orders::quantity(&raw) {
                                                                    state.cart.update(|v|if let Some(item)=v.iter_mut().find(|x|x.product_id==pid_qty){item.quantity_milli=q;});
                                                                }else{
                                                                    event_target::<web_sys::HtmlInputElement>(&ev).set_value(&(c.quantity_milli as f64/1000.).to_string());
                                                                    state.notify("Jumlah harus positif, maksimal 3 desimal",true);
                                                                }
                                                            }/>
                                                        <button
                                                            type="button"
                                                            class="h-7 w-7 rounded-lg border border-slate-200 text-sm font-bold hover:bg-slate-100"
                                                            disabled=move || checkout_busy.get()
                                                            on:click=move |_| {
                                                                state.cart.update(|v| {
                                                                    if let Some(item) = v.iter_mut().find(|x| x.product_id == pid_inc) {
                                                                        item.quantity_milli += 1_000;
                                                                    }
                                                                });
                                                            }
                                                        >"+"</button>
                                                        <span class="w-20 text-right text-sm font-semibold tabular-nums">
                                                            {line_total.format_idr()}
                                                        </span>
                                                    </div>
                                                </div>
                                            }
                                        }
                                    />
                                </div>
                            }.into_any()
                        }
                    }}
                </div>

                {can_sell.then(|| view! { <HeldCartsView workspace=held /> })}
                <div class="border-t border-slate-200 pt-3 space-y-3">
                    <label class="flex items-center justify-between text-xs text-slate-600 cursor-pointer">
                        <span>"Tambahkan pajak"</span>
                        <input
                            type="checkbox"
                            class="h-4 w-4 accent-teal-700"
                            data-testid="pos-apply-ppn"
                            prop:checked=move || apply_ppn.get()
                            disabled=move || checkout_busy.get()
                            on:change=move |ev| apply_ppn.set(event_target_checked(&ev))
                        />
                    </label>

                    <Show when=move ||apply_ppn.get()>
                        <label class="text-sm">"Tarif (%) "<input class="border rounded-lg w-24 p-2" type="number" min="0" max="100" step="0.01" prop:value=move ||rate.get() as f64/100.
                            on:input=move |ev|rate.set(event_target_value(&ev).parse::<f64>().ok().filter(|v|(0.0..=100.).contains(v)).map(|v|(v*100.).round() as i32).unwrap_or(-1)) /></label>
                    </Show>
                    {can_discount.then(||view!{
                        <promo::PromoPanel app=state sub=Signal::derive(move ||cart_totals.get().0.0) />
                        <Show when=move ||discount.get()!=Deal::Cash(0)>
                        <div class="flex justify-between items-center text-sm"><strong>{move ||format!("{} −{}",discount.get().label(),MoneyIdr(savings.get()).format_idr())}</strong>
                        <button type="button" on:click=move |_|discount.set(Deal::Cash(0))>"Batalkan promo"</button></div>
                        </Show>
                    })}
                    <div class="space-y-1 text-sm">
                        <div class="flex justify-between text-slate-600">
                            <span>"Subtotal"</span>
                            <span class="tabular-nums">{move || cart_totals.get().0.format_idr()}</span>
                        </div>
                        <div class="flex justify-between text-slate-600">
                            <span>"Pajak"</span>
                            <span class="tabular-nums">{move || cart_totals.get().1.format_idr()}</span>
                        </div>
                        <div class="flex justify-between text-base font-bold text-slate-900 pt-1 border-t border-slate-100">
                            <span>"Total Bayar"</span>
                            <span class="tabular-nums" data-testid="cart-grand-total">
                                {move || cart_totals.get().2.format_idr()}
                            </span>
                        </div>
                    </div>

                    {can_record_bank.then(||view!{<BankTenderFields bank=bank busy=checkout_busy offline=offline cash_due=cash_due/>})}
                    <crm::CashierMembership selected=sale_member code=member_code searching=member_search_busy status=member_status checkout_busy=checkout_busy />
                    <div class="space-y-2" class:hidden=move ||bank.full()>
                        <label for="cash-tendered" class="block text-xs font-semibold text-slate-700">"Uang Tunai Diterima (Rp)"</label>
                        <input
                            type="number"
                            min="0"
                            step="1"
                            id="cash-tendered"
                            data-testid="input-cash-tendered"
                            placeholder="Kosongkan untuk uang pas"
                            class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums focus:border-teal-600 focus:outline-none"
                            prop:value=move || cash_input.get()
                            on:input=move |ev| cash_input.set(event_target_value(&ev))
                        />
                        <div class="grid grid-cols-4 gap-1.5 text-xs">
                            <button
                                type="button"
                                class="rounded-lg border border-slate-200 py-1.5 font-medium hover:bg-slate-50"
                                on:click=move |_| cash_input.set(cash_due.get_untracked().to_string())
                            >"Pas"</button>
                            <button
                                type="button"
                                class="rounded-lg border border-slate-200 py-1.5 font-medium hover:bg-slate-50 tabular-nums"
                                on:click=move |_| cash_input.set("20000".into())
                            >"20rb"</button>
                            <button
                                type="button"
                                class="rounded-lg border border-slate-200 py-1.5 font-medium hover:bg-slate-50 tabular-nums"
                                on:click=move |_| cash_input.set("50000".into())
                            >"50rb"</button>
                            <button
                                type="button"
                                class="rounded-lg border border-slate-200 py-1.5 font-medium hover:bg-slate-50 tabular-nums"
                                on:click=move |_| cash_input.set("100000".into())
                            >"100rb"</button>
                        </div>
                    </div>

                    <output class="block text-sm font-bold text-teal-800" data-testid="cash-preview">
                        {move || {
                            let total = cash_due.get();
                            if state.cart.get().is_empty() || bank.full() { return String::new(); }
                            let raw=cash_input.get();
                            let paid=if raw.is_empty(){total}else{raw.parse::<i64>().unwrap_or(-1)};
                            if paid < 0 { return "Periksa uang tunai".to_owned(); }
                            if paid < total { format!("Kurang {}", MoneyIdr(total-paid).format_idr()) }
                            else { format!("Kembalian {}", MoneyIdr(paid-total).format_idr()) }
                        }}
                    </output>
                    <button
                        type="button"
                        data-testid="btn-checkout-cash"
                        disabled=move || !can_sell || checkout_busy.get() || member_search_busy.get() || state.cart.with(Vec::is_empty)
                        class="w-full rounded-xl bg-teal-700 py-3 text-sm font-bold text-white hover:bg-teal-800 disabled:opacity-40 transition"
                        on:click=complete_cash_sale
                    >
                        {move || if checkout_busy.get() {
                            "Menyimpan Transaksi..."
                        } else if bank.full() {
                            "Catat nontunai"
                        } else if bank.enabled.get() {
                            "Catat Tunai & Transfer"
                        } else if state.sync_mode.get() == SyncOperatingMode::Offline {
                            "Bayar Tunai (Simpan Offline)"
                        } else {
                            "Bayar Tunai & Cetak Struk"
                        }}
                    </button>
                </div>
            </aside>
        </div>
    }
}

// ============================================================================
// B. Catalog & Append-Only Inventory Ledger
// ============================================================================

#[component]
fn CatalogInventoryView() -> impl IntoView {
    let state = expect_context::<AppState>();
    let auth_opt = state.auth.get_untracked();
    let can_write = auth_opt
        .as_ref()
        .map(|a| a.role.has_permission(Permission::CatalogWrite))
        .unwrap_or(false);
    let default_unit = auth_opt
        .as_ref()
        .map(|a| a.sector.profile().default_unit.to_string())
        .unwrap_or_else(|| "pcs".to_string());

    let default_service = auth_opt.as_ref().is_some_and(|a| {
        matches!(
            a.sector,
            SectorCode::Salon | SectorCode::Laundry | SectorCode::Carwash
        )
    });
    let service = RwSignal::new(default_service);
    let sku = RwSignal::new(String::new());
    let name = RwSignal::new(String::new());
    let category = RwSignal::new("Utama".to_string());
    let brand = RwSignal::new(String::new());
    let barcode = RwSignal::new(String::new());
    let item_code = RwSignal::new(String::new());
    let unit = RwSignal::new(default_unit);
    let price = RwSignal::new(String::new());
    let cost = RwSignal::new(String::new());
    let opening = RwSignal::new(String::new());
    let min_stock = RwSignal::new(String::new());
    let busy = RwSignal::new(false);

    let query = RwSignal::new(String::new());
    let adding = RwSignal::new(false);
    let low_only = RwSignal::new(false);
    use newsystem_pos_shared_types::{ProductAction::*, ProductChange};
    let inactive = RwSignal::new(None::<Vec<ProductDto>>);
    let toggle = move |_| {
        if inactive.get_untracked().is_some() {
            inactive.set(None);
            return;
        }
        let Some(auth) = state.auth.get_untracked() else {
            return;
        };
        busy.set(true);
        spawn_local(async move {
            match api::inactive_products(&auth.token).await {
                Ok(cat) => inactive.set(Some(cat.products)),
                Err(e) => state.notify(e.display_message(), true),
            }
            busy.set(false);
        });
    };
    let save = move |req: ProductChange| {
        let Some(auth) = state.auth.get_untracked() else {
            return;
        };
        busy.set(true);
        spawn_local(async move {
            match api::change_product(&auth.token, &req).await {
                Ok(_) => {
                    inactive.set(None);
                    state.notify("Perubahan produk tersimpan", false);
                    refresh_cloud_views(state, auth);
                }
                Err(e) => state.notify(e.display_message(), true),
            }
            busy.set(false);
        });
    };
    let visible = Memo::new(move |_| {
        let q = query.get().trim().to_lowercase();
        let low = low_only.get();
        inactive
            .get()
            .unwrap_or_else(|| state.products.get())
            .into_iter()
            .filter(|p| {
                (!low || !p.is_service && p.stock_milli <= p.min_stock_milli)
                    && matches_product(p, &q)
            })
            .collect::<Vec<_>>()
    });
    let photo = RwSignal::new(None::<String>);
    let manual_vision = RwSignal::new(false);
    let on_create = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let Some(auth) = state.auth.get_untracked() else {
            return;
        };
        if busy.get_untracked() {
            return;
        }
        let Some(jpeg) = photo.get_untracked() else {
            state.notify("Pilih foto produk terlebih dahulu.", true);
            return;
        };
        busy.set(true);
        let req = CreateProductRequest {
            photo_jpeg: Some(jpeg),
            is_service: service.get_untracked(),
            idempotency_key: new_uuid_v7(),
            sku: if sku.get_untracked().trim().is_empty() {
                format!("NS-{}", &new_uuid_v7()[24..])
            } else {
                sku.get_untracked()
            },
            barcode: Some(barcode.get_untracked()),
            brand: Some(brand.get_untracked()),
            item_code: Some(item_code.get_untracked()),
            name: name.get_untracked(),
            category: category.get_untracked(),
            unit: unit.get_untracked(),
            price_idr: price.get_untracked().parse().unwrap_or(0),
            cost_idr: if service.get_untracked() {
                0
            } else {
                cost.get_untracked().parse().unwrap_or(0)
            },
            opening_stock_milli: if service.get_untracked() {
                0
            } else {
                opening.get_untracked().parse::<i64>().unwrap_or(0) * 1_000
            },
            min_stock_milli: if service.get_untracked() {
                0
            } else {
                min_stock.get_untracked().parse::<i64>().unwrap_or(0) * 1_000
            },
        };
        spawn_local(async move {
            let res = api::create_product(&auth.token, &req).await;
            busy.set(false);
            match res {
                Ok(created) => {
                    photo.set(None);
                    inactive.set(None);
                    adding.set(false);
                    query.set(String::new());
                    low_only.set(false);
                    for field in [price, cost, opening, min_stock] {
                        field.set(String::new());
                    }
                    sku.set(String::new());
                    name.set(String::new());
                    brand.set(String::new());
                    barcode.set(String::new());
                    item_code.set(String::new());
                    state.notify(
                        format!("Produk {} berhasil ditambahkan", created.product.name),
                        false,
                    );
                    refresh_cloud_views(state, auth);
                }
                Err(e) => state.notify(e.display_message(), true),
            }
        });
    };

    view! {
        <div class="space-y-6">
            {can_write.then(|| view! { <catalog_bulk::CatalogBulk /> })}
            {can_write.then(|| view! {
                <section class="rounded-2xl border border-slate-200 bg-white p-5 shadow-2xs space-y-4">
                    <button class="phone-add" aria-expanded=move || adding.get().to_string()
                        on:click=move |_| adding.update(|v| *v = !*v)>
                        {move || if adding.get() { "− Tutup formulir" } else { "+ Tambah produk" }}
                    </button>
                    <h2 class="font-bold hidden sm:block">"Tambah produk"</h2>
                    <form class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3" on:submit=on_create>
                        <div class="photo-entry">
                            {move ||photo.get().map(|data|view!{<img alt="Pratinjau produk" src=format!("data:image/jpeg;base64,{data}")/>})}
                            <div><strong>"Foto produk (wajib)"</strong>
                                <p class="text-xs">"JPG, PNG atau WebP hingga 16 MB"</p>
                                <vision::VisionChoice enabled=manual_vision busy=busy />
                                <label class="photo-choice">{move ||if photo.with(Option::is_some){"Ganti foto"}else{"Pilih foto"}}
                                    <input type="file" accept="image/jpeg,image/png,image/webp" disabled=move ||busy.get() on:change=move |ev|{
                                        let Some(file)=catalog_bulk::files(&ev).and_then(|l|l.item(0)) else{return};
                                        event_target::<web_sys::HtmlInputElement>(&ev).set_value("");
                                        busy.set(true);
                                        photo.set(None);
                                        spawn_local(async move{
                                            match menu::compress(file.clone()).await{
                                                Ok(data)=>{
                                                    if photo.try_set(Some(data)).is_some(){return}
                                                    if manual_vision.get_untracked() {
                                                        let result=vision::scan(state,&file,newsystem_pos_shared_types::VisionTask::Product).await;
                                                        if let Some(true)=name.try_with_untracked(|v|v.trim().is_empty()){
                                                            if let Some(row)=result.and_then(|v|v.items.into_iter().next()){
                                                                name.set(row.name);
                                                                state.notify("Periksa saran nama dari Agnes.",false);
                                                            }else{
                                                                let text=catalog_bulk::scan_photo(file).await.unwrap_or_default();
                                                                if name.try_with_untracked(|v|v.trim().is_empty())==Some(true){
                                                                    name.set(catalog_bulk::suggested_name(&text).unwrap_or_default());
                                                                    state.notify("Agnes tidak tersedia. Periksa nama dari pembacaan lokal.",false);
                                                                }
                                                            }
                                                        }
                                                    }
                                                },
                                                Err(_)=>state.notify("Foto tidak terbaca. Pilih foto lain hingga 16 MB.",true)
                                            }
                                            let _=busy.try_set(false);
                                        });
                                    }/>
                                </label>
                            </div>
                        </div>
                        <label class="grid gap-1 text-xs">"Jenis"<select class="rounded-xl border p-2" data-testid="product-kind" on:change=move |ev|service.set(event_target_value(&ev)=="service")>
                            <option value="goods" selected=move ||!service.get()>"Barang / menu"</option>
                            <option value="service" selected=move ||service.get()>"Jasa tanpa stok"</option>
                        </select></label>
                        <Show when=move ||service.get()><p class="text-xs">"Catat biaya jasa di Biaya Operasional. Stok dan HPP persediaan tidak digunakan."</p></Show>
                        <label class="grid gap-1 text-xs">"Nama produk atau jasa"<input
                            type="text"
                            required=true
                            data-testid="input-prod-name"
                            placeholder="Nama Produk"
                            class="rounded-xl border border-slate-300 px-3 py-2 text-sm"
                            prop:value=move || name.get()
                            on:input=move |ev| name.set(event_target_value(&ev))
                        /></label>
                        <label class="grid gap-1 text-xs">"SKU"<input
                            type="text"
                            data-testid="input-prod-sku"
                            placeholder="Otomatis"
                            class="rounded-xl border border-slate-300 px-3 py-2 text-sm"
                            prop:value=move || sku.get()
                            on:input=move |ev| sku.set(event_target_value(&ev))
                        /></label>
                        <label class="grid gap-1 text-xs">"Harga jual (Rp)"<input
                            type="number"
                            required=true
                            min="0"
                            data-testid="input-prod-price"
                            placeholder="Harga Jual (Rp)"
                            class="rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"
                            prop:value=move || price.get()
                            on:input=move |ev| price.set(event_target_value(&ev))
                        /></label>
                        <Show when=move ||!service.get()><label class="grid gap-1 text-xs">"Modal per unit (Rp)"<input
                            type="number"
                            required=true
                            min="0"
                            data-testid="input-prod-cost"
                            placeholder="HPP / Modal (Rp)"
                            class="rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"
                            prop:value=move || cost.get()
                            on:input=move |ev| cost.set(event_target_value(&ev))
                        /></label></Show>
                        <Show when=move ||!service.get()><label class="grid gap-1 text-xs">"Stok awal"<input
                            type="number"
                            required=true
                            min="0"
                            data-testid="input-prod-stock"
                            placeholder="Stok Awal"
                            class="rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"
                            prop:value=move || opening.get()
                            on:input=move |ev| opening.set(event_target_value(&ev))
                        /></label></Show>
                        <label class="grid gap-1 text-xs">"Satuan"<input
                            type="text"
                            required=true
                            placeholder="Satuan (pcs/cup/kg)"
                            class="rounded-xl border border-slate-300 px-3 py-2 text-sm"
                            prop:value=move || unit.get()
                            on:input=move |ev| unit.set(event_target_value(&ev))
                        /></label>
                        <Show when=move ||!service.get()><label class="grid gap-1 text-xs">"Stok minimum"<input
                            type="number"
                            min="0"
                            placeholder="Stok Minimum"
                            class="rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"
                            prop:value=move || min_stock.get()
                            on:input=move |ev| min_stock.set(event_target_value(&ev))
                        /></label></Show>
                        <details class="sm:col-span-2 lg:col-span-4">
                            <summary class="text-sm font-semibold cursor-pointer">"Merek, kode barang & barcode (opsional)"</summary>
                            <div class="grid sm:grid-cols-3 gap-3 mt-3">
                        <label class="grid gap-1 text-xs">"Merek"<input class="rounded-xl border border-slate-300 px-3 py-2 text-sm" maxlength="80" prop:value=move || brand.get() on:input=move |ev| brand.set(event_target_value(&ev)) /></label>
                        <label class="grid gap-1 text-xs">"Kode barang"<input class="rounded-xl border border-slate-300 px-3 py-2 text-sm" maxlength="80" prop:value=move || item_code.get() on:input=move |ev| item_code.set(event_target_value(&ev)) /></label>
                        <label class="grid gap-1 text-xs">"Barcode"<input class="rounded-xl border border-slate-300 px-3 py-2 text-sm" maxlength="80" prop:value=move || barcode.get() on:input=move |ev| barcode.set(event_target_value(&ev)) /></label>
                            </div>
                        </details>
                        <button
                            type="submit"
                            data-testid="btn-create-product"
                            disabled=move || busy.get() || photo.with(Option::is_none)
                            class="rounded-xl bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800 disabled:opacity-50"
                        >
                            {move || if busy.get() { "Menyimpan..." } else { "+ Simpan Produk" }}
                        </button>
                    </form>
                </section>
            })}

            <section class="rounded-2xl border border-slate-200 bg-white overflow-hidden shadow-2xs">
                <div class="px-5 py-3.5 border-b border-slate-100 flex items-center justify-between">
                    <h3 class="text-sm font-bold text-slate-900">{move || if inactive.get().is_some() {"Produk nonaktif"}else{"Daftar produk"}}</h3>
                    {can_write.then(||view!{<button class="rounded-xl border px-3 py-2" disabled=move ||busy.get() on:click=toggle>{move || if inactive.get().is_some() {"Lihat aktif"}else{"Lihat nonaktif"}}</button>})}
                    <span class="text-xs text-slate-500 tabular-nums">{move || format!("{} SKU", visible.get().len())}</span>
                </div>
                <div class="flex flex-wrap gap-3 px-5 py-3 items-center text-sm">
                    <MenuBook/>
                    <input type="search" class="min-w-0 flex-1 border rounded-xl px-3 py-2" placeholder="Cari nama, SKU, merek atau barcode" aria-label="Cari produk" prop:value=move || query.get() on:input=move |ev| query.set(event_target_value(&ev)) />
                    <button class="rounded-xl border px-3 py-2" aria-pressed=move || low_only.get().to_string()
                        on:click=move |_| low_only.update(|v| *v = !*v)>
                        {move || format!("Stok menipis ({})",state.products.get().iter().filter(|p| !p.is_service && p.stock_milli <= p.min_stock_milli).count())}
                    </button>
                </div>
                <Show when=move || visible.get().is_empty()>
                    <p class="text-sm text-slate-600 px-5 pb-5">{move || if inactive.get().is_none() && state.products.get().is_empty() { "Belum ada produk di katalog." } else { "Tidak ada produk yang cocok dengan pencarian dan filter." }}</p>
                </Show>
                <div class="overflow-x-auto">
                    <table class="w-full text-left text-sm">
                        <thead class="bg-slate-50 text-xs uppercase text-slate-500">
                            <tr>
                                <th class="px-4 py-2.5">"SKU"</th>
                                <th class="px-4 py-2.5">"Nama"</th>
                                <th class="px-4 py-2.5 text-right">"Harga Jual"</th>
                                <th class="px-4 py-2.5 text-right">"HPP"</th>
                                <th class="px-4 py-2.5 text-right">"Margin"</th>
                                <th class="px-4 py-2.5 text-right">"Stok"</th>
                                {can_write.then(|| view! { <th class="px-4 py-2.5 text-right">"Kelola"</th> })}
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-slate-100">
                            <For
                                each=move || visible.get()
                                key=|p| format!("{}-{}-{}", p.id, p.stock_milli,p.version)
                                children=move |p| {
                                    let pid = p.id.clone();
                                    let margin = p.price_idr - p.cost_idr;
                                    view! {
                                        <tr>
                                            <td class="px-4 py-2.5 font-mono text-xs text-slate-600">
                                                {p.sku.clone()}
                                                {p.item_code.clone().map(|code| view! { <span class="block">{code}</span> })}
                                            </td>
                                            <td class="px-4 py-2.5 font-medium text-slate-900">
                                                {p.has_photo.then(||view!{<Picture id=p.id.clone()/>})}
                                                {p.name.clone()}
                                                <span class="block text-xs font-normal text-slate-600">
                                                    {[p.brand.clone().unwrap_or_default(), p.category.clone()].into_iter()
                                                        .filter(|item| !item.is_empty()).collect::<Vec<_>>().join(" · ")}
                                                </span>
                                            </td>
                                            <td class="px-4 py-2.5 text-right tabular-nums">{MoneyIdr(p.price_idr).format_idr()}</td>
                                            <td class="px-4 py-2.5 text-right tabular-nums text-slate-500">{MoneyIdr(p.cost_idr).format_idr()}</td>
                                            <td class="px-4 py-2.5 text-right tabular-nums text-emerald-700 font-medium">{if p.is_service{"—".into()}else{MoneyIdr(margin).format_idr()}}</td>
                                            <td class="px-4 py-2.5 text-right tabular-nums font-semibold">
                                                {if p.is_service {"Jasa".to_string()}else{format!("{} {}", QuantityMilli(p.stock_milli).format_display(), p.unit)}}
                                            </td>
                                            {can_write.then(|| {
                                                let title=p.name.clone();
                                                let deletion= format!("Hapus {} dari katalog? Riwayat transaksi tetap tersimpan. Produk tidak bisa diaktifkan kembali dan SKU tetap terpakai.",title);
                                                let request=move |action|save(ProductChange{id:pid.clone(),version:p.version,action});
                                                let rename=request.clone();
                                                let upload=request.clone();
                                                let remove=request.clone();
                                                let switch=request.clone();
                                                let stock_id=p.id.clone();
                                                let adjust=move |incoming:bool|{
                                                    let Some(auth)=state.auth.get_untracked() else{return};
                                                    let reason=if incoming {"Stok masuk manual"}else{"Stok keluar manual"};
                                                    let Some(raw)=web_sys::window().and_then(|w|w.prompt_with_message(reason).ok().flatten()) else{return};
                                                    let Some(qty)=orders::quantity(&raw.replace(',',".")).filter(|q|*q>0) else{state.notify("Periksa jumlah stok",true);return};
                                                    let req=StockAdjustmentRequest{idempotency_key:new_uuid_v7(),product_id:stock_id.clone(),delta_milli:if incoming {qty}else{-qty},reason:reason.into(),unit_cost_idr:None};
                                                    busy.set(true);
                                                    spawn_local(async move{
                                                        match api::adjust_stock(&auth.token,&req).await{
                                                            Ok(_)=>{state.notify(format!("{} · {}",reason,QuantityMilli(qty).format_display()),false);refresh_cloud_views(state,auth);}
                                                            Err(e)=>state.notify(e.display_message(),true),
                                                        }
                                                        busy.set(false);
                                                    });
                                                };
                                                let add=adjust.clone();
                                                view! {
                                                    <td class="product-actions px-4 py-2.5">
                                                      <fieldset disabled=move ||busy.get()>
                                                        <label class="photo-choice">
                                                            {if p.has_photo {"Ganti foto"}else{"Tambah foto"}}
                                                            <input type="file" accept="image/jpeg,image/png,image/webp" on:change=move |ev|{
                                                                let input=event_target::<web_sys::HtmlInputElement>(&ev);
                                                                let Some(file)=input.files().and_then(|f|f.item(0)) else{return};
                                                                input.set_value("");
                                                                busy.set(true);
                                                                let send=upload.clone();
                                                                spawn_local(async move{
                                                                    match menu::compress(file).await{
                                                                        Ok(data)=>send(Photo(Some(data))),
                                                                        Err(_)=>{busy.set(false);state.notify("Pilih foto JPG, PNG atau WebP hingga 16 MB yang bisa dibuka.",true);}
                                                                    }
                                                                });
                                                            }/>
                                                        </label>
                                                        {p.has_photo.then(||view!{<button on:click=move |_|{
                                                            if web_sys::window().is_some_and(|w|w.confirm_with_message("Hapus foto produk ini?").unwrap_or(false)){remove(Photo(None));}
                                                        }>"Hapus foto"</button>})}
                                                        {(!p.is_service && p.active).then(||view!{
                                                            <button on:click=move |_|add(true)>"+ Stok"</button>
                                                            <button on:click=move |_|adjust(false)>"− Stok"</button>
                                                        })}
                                                        <button on:click=move |_|{
                                                            if let Some(n)=web_sys::window().and_then(|w|w.prompt_with_message_and_default("Nama produk",&title).ok().flatten()){
                                                                if n.trim()!=title {rename(Rename(n));}
                                                            }
                                                        }>"Ubah nama"</button>
                                                        <button on:click=move |_|switch(if p.active {Deactivate}else{Activate})>{if p.active {"Nonaktifkan"}else{"Aktifkan"}}</button>
                                                        <button class="text-red-700" on:click=move |_|{
                                                            if web_sys::window().is_some_and(|w|w.confirm_with_message(&deletion).unwrap_or(false)){request(Delete);}
                                                        }>"Hapus"</button>
                                                      </fieldset>
                                                    </td>
                                                }
                                            })}
                                        </tr>
                                    }
                                }
                            />
                        </tbody>
                    </table>
                </div>
            </section>

            <section class="rounded-2xl border border-slate-200 bg-white overflow-hidden shadow-2xs">
                <div class="px-5 py-3.5 border-b border-slate-100">
                    <h3 class="text-sm font-bold text-slate-900">"Riwayat perubahan stok"</h3>
                </div>
                <div class="overflow-x-auto">
                    <table class="w-full text-left text-xs">
                        <thead class="bg-slate-50 uppercase text-slate-500">
                            <tr>
                                <th class="px-4 py-2">"Waktu (WIB)"</th>
                                <th class="px-4 py-2">"Produk"</th>
                                <th class="px-4 py-2">"Tipe Mutasi"</th>
                                <th class="px-4 py-2 text-right">"Delta"</th>
                                <th class="px-4 py-2 text-right">"HPP Satuan"</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-slate-100">
                            <For
                                each=move || state.ledger.get()
                                key=|m| m.id.clone()
                                children=move |m| {
                                    let delta_cls = if m.quantity_delta_milli > 0 {
                                        "text-emerald-700 font-semibold"
                                    } else {
                                        "text-rose-700 font-semibold"
                                    };
                                    view! {
                                        <tr>
                                            <td class="px-4 py-2 tabular-nums text-slate-500">{format_wib_timestamp(&m.created_at)}</td>
                                            <td class="px-4 py-2 font-medium">{format!("{} ({})", m.product_name, m.sku)}</td>
                                            <td class="px-4 py-2"><span class="rounded bg-slate-100 px-1.5 py-0.5 font-mono">{m.movement_type}</span></td>
                                            <td class=format!("px-4 py-2 text-right tabular-nums {delta_cls}")>
                                                {format!("{}{}", if m.quantity_delta_milli > 0 { "+" } else { "" }, QuantityMilli(m.quantity_delta_milli).format_display())}
                                            </td>
                                            <td class="px-4 py-2 text-right tabular-nums">{MoneyIdr(m.unit_cost_idr).format_idr()}</td>
                                        </tr>
                                    }
                                }
                            />
                        </tbody>
                    </table>
                </div>
            </section>
        </div>
    }
}

// ============================================================================
// C. Transactions History & Durable Outbox Queue
// ============================================================================

#[component]
fn TransactionsView() -> impl IntoView {
    let state = expect_context::<AppState>();
    let can_refund = state
        .auth
        .get_untracked()
        .map(|a| a.role.has_permission(Permission::SalesRefund))
        .unwrap_or(false);

    let can_record_bank_refund = state
        .auth
        .get_untracked()
        .is_some_and(|auth| auth.role.has_permission(Permission::ManualBankPayment));
    view! {
        <div class="space-y-6">
            // Durable Offline Outbox Section
            <section class="rounded-2xl border border-amber-200 bg-amber-50/50 p-5 space-y-3" data-testid="outbox-panel">
                <div class="flex items-center justify-between">
                    <div>
                        <h2 class="text-sm font-bold text-slate-900">"Antrean Outbox Lokal (IndexedDB)"</h2>
                        <p class="text-xs text-slate-600">"Transaksi offline tersimpan permanen di perangkat ini sampai cloud mengonfirmasi."</p>
                    </div>
                    <button
                        type="button"
                        data-testid="btn-flush-outbox"
                        class="rounded-xl bg-teal-700 px-3.5 py-2 text-xs font-semibold text-white hover:bg-teal-800"
                        on:click=move |_| flush_outbox(state)
                    >"Sinkronkan Antrean"</button>
                </div>
                {move || {
                    let ob = state.outbox.get();
                    if ob.is_empty() {
                        view! {
                            <p class="text-xs font-medium text-emerald-700" data-testid="outbox-empty-label">
                                "Semua transaksi telah tersinkronisasi ke cloud (0 tertunda)."
                            </p>
                        }.into_any()
                    } else {
                        view! {
                            <div class="space-y-2" data-testid="outbox-items-list">
                                <For
                                    each=move || state.outbox.get()
                                    key=|r| format!("{}-{}", r.id, r.retry_count)
                                    children=move |r| {
                                        view! {
                                            <div class="rounded-xl border border-amber-200 bg-white px-4 py-3 flex items-center justify-between text-xs">
                                                <div>
                                                    <span class="font-bold text-slate-900">{r.local_receipt_preview.receipt_number.clone()}</span>
                                                    <span class="ml-2 rounded bg-amber-100 px-1.5 py-0.5 font-mono text-amber-900">{format!("{:?}", r.state)}</span>
                                                    <p class="text-slate-500 mt-0.5">{format!("Dibuat: {} · Retry: {}", format_wib_timestamp(&r.created_at), r.retry_count)}</p>
                                                </div>
                                                <span class="text-sm font-bold tabular-nums">{MoneyIdr(r.local_receipt_preview.grand_total_idr).format_idr()}</span>
                                            </div>
                                        }
                                    }
                                />
                            </div>
                        }.into_any()
                    }
                }}
            </section>

            // Authoritative & Local Transactions Table
            <section class="rounded-2xl border border-slate-200 bg-white overflow-hidden shadow-2xs">
                <div class="px-5 py-3.5 border-b border-slate-100 flex items-center justify-between">
                    <h3 class="text-sm font-bold text-slate-900">"Riwayat Transaksi"</h3>
                    <span class="text-xs text-slate-500 tabular-nums">{move || format!("{} transaksi", state.transactions.get().len())}</span>
                </div>
                <div class="overflow-x-auto">
                    <table class="w-full text-left text-sm" data-testid="transactions-table">
                        <thead class="bg-slate-50 text-xs uppercase text-slate-500">
                            <tr>
                                <th class="px-4 py-2.5">"Struk"</th>
                                <th class="px-4 py-2.5">"Waktu (WIB)"</th>
                                <th class="px-4 py-2.5">"Status Sync"</th>
                                <th class="px-4 py-2.5 text-right">"Total"</th>
                                <th class="px-4 py-2.5 text-right">"Laba Kotor"</th>
                                <th class="px-4 py-2.5 text-right">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-slate-100">
                            <For
                                each=move || state.transactions.get()
                                key=|t| format!("{}-{}-{:?}", t.id, t.status, t.sync_state)
                                children=move |t| {
                                    let t_view = t.clone();
                                    let tx_id_refund = t.id.clone();
                                    let is_confirmed = t.sync_state == OfflineTxState::CloudConfirmed
                                        || t.sync_state == OfflineTxState::ReconciliationRequired;
                                    let bank_payment_amount = t.bank_tender.as_ref().map(|tender| tender.amount_idr);
                                    let can_refund_this = can_refund && is_confirmed && t.status == "COMPLETED"
                                        && (bank_payment_amount.is_none() || can_record_bank_refund);
                                    let cash_refund_amount = t.grand_total_idr - bank_payment_amount.unwrap_or_default();
                                    view! {
                                        <tr>
                                            <td class="px-4 py-2.5 font-mono text-xs font-semibold text-slate-900">
                                                {t.receipt_number.clone()}
                                                {t.was_offline.then(|| view! {
                                                    <span class="ml-1.5 rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-sans text-slate-600">"Asal Offline"</span>
                                                })}
                                            </td>
                                            <td class="px-4 py-2.5 text-xs text-slate-500 tabular-nums">{format_wib_timestamp(&t.client_created_at)}</td>
                                            <td class="px-4 py-2.5 text-xs">
                                                {if t.status == "REFUNDED" {
                                                    view! { <span class="rounded-full bg-rose-100 px-2 py-0.5 font-semibold text-rose-800">"REFUNDED"</span> }.into_any()
                                                } else if t.reconciliation_required {
                                                    view! { <span class="rounded-full bg-orange-100 px-2 py-0.5 font-semibold text-orange-800">"Perlu Rekonsiliasi"</span> }.into_any()
                                                } else if is_confirmed {
                                                    view! { <span class="rounded-full bg-emerald-100 px-2 py-0.5 font-semibold text-emerald-800">"Terkonfirmasi Cloud"</span> }.into_any()
                                                } else {
                                                    view! { <span class="rounded-full bg-amber-100 px-2 py-0.5 font-semibold text-amber-800">"Menunggu Sync"</span> }.into_any()
                                                }}
                                            </td>
                                            <td class="px-4 py-2.5 text-right font-semibold tabular-nums">{MoneyIdr(t.grand_total_idr).format_idr()}</td>
                                            <td class="px-4 py-2.5 text-right tabular-nums text-emerald-700">{MoneyIdr(t.gross_profit_idr).format_idr()}</td>
                                            <td class="px-4 py-2.5 text-right space-x-2">
                                                <button
                                                    type="button"
                                                    class="rounded-lg border border-slate-200 px-2.5 py-1 text-xs font-semibold hover:bg-slate-50"
                                                    on:click=move |_| state.receipt_modal.set(Some(t_view.clone()))
                                                >"Struk"</button>
                                                {can_refund_this.then(|| view! {
                                                    <button
                                                        type="button"
                                                        class="rounded-lg border border-rose-200 px-2.5 py-1 text-xs font-semibold text-rose-700 hover:bg-rose-50"
                                                        on:click=move |_| {
                                                            let Some(auth) = state.auth.get_untracked() else { return; };
                                                            let Some(reason)=web_sys::window().and_then(|w|w.prompt_with_message("Refund seluruh transaksi? Isi alasan untuk melanjutkan.").ok().flatten()).filter(|r| !r.trim().is_empty()) else{return;};
                                                            let bank_refund_reference = if let Some(amount) = bank_payment_amount {
                                                                let request = format!("Setelah mengembalikan {} tunai dan {} nontunai, masukkan referensi pengembalian.",
                                                                    MoneyIdr(cash_refund_amount).format_idr(), MoneyIdr(amount).format_idr());
                                                                let Some(reference) = web_sys::window().and_then(|window| window.prompt_with_message(&request).ok().flatten()) else { return; };
                                                                if reference.trim().is_empty() {
                                                                    state.notify("Isi referensi transfer pengembalian.",true);
                                                                    return;
                                                                }
                                                                Some(reference)
                                                            } else { None };
                                                            let req = RefundSaleRequest {
                                                                bank_refund_reference,
                                                                idempotency_key: new_uuid_v7(),
                                                                reason,
                                                            };
                                                            let sid = tx_id_refund.clone();
                                                            spawn_local(async move {
                                                                match api::refund_sale(&auth.token, &sid, &req).await {
                                                                    Ok(_) => {
                                                                        state.notify("Refund selesai; stok & jurnal otomatis dibalik", false);
                                                                        refresh_cloud_views(state, auth);
                                                                    }
                                                                    Err(e) => state.notify(e.display_message(), true),
                                                                }
                                                            });
                                                        }
                                                    >{if bank_payment_amount.is_some() && cash_refund_amount==0 {"Catat refund nontunai"}else if bank_payment_amount.is_some() { "Catat refund gabungan" } else { "Refund" }}</button>
                                                })}
                                            </td>
                                        </tr>
                                    }
                                }
                            />
                        </tbody>
                    </table>
                </div>
            </section>
        </div>
    }
}

// ============================================================================
// D. Owner Command Center & Double-Entry Financial Verification
// ============================================================================

#[component]
fn OwnerFinanceView() -> impl IntoView {
    let state = expect_context::<AppState>();

    view! {
        <div class="space-y-6">
            {move || match state.report.get() {
                None => view! {
                    <div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
                        "Memuat laporan keuangan terverifikasi dari cloud..."
                    </div>
                }.into_any(),
                Some(rep) => {
                    let tb_badge = if rep.trial_balance_balanced {
                        "border-emerald-200 bg-emerald-50 text-emerald-900"
                    } else {
                        "border-rose-200 bg-rose-50 text-rose-900"
                    };
                    let inv_badge = if rep.inventory_ledger_reconciled {
                        "border-emerald-200 bg-emerald-50 text-emerald-900"
                    } else {
                        "border-rose-200 bg-rose-50 text-rose-900"
                    };
                    view! {
                        <div class="flex flex-wrap items-center justify-between gap-2 text-xs text-slate-600">
                            <span class="font-semibold text-teal-800">
                                {format!("Data Cloud Terkonfirmasi · Outlet Seq #{}", rep.latest_outlet_seq)}
                            </span>
                            <span class="tabular-nums">{format!("Diperbarui: {}", format_wib_timestamp(&rep.generated_at))}</span>
                        </div>

                        <div class="grid grid-cols-2 lg:grid-cols-5 gap-3" data-testid="owner-kpi-grid">
                            <KpiCard label="Omzet Bersih" value=MoneyIdr(rep.net_revenue_idr).format_idr() sub=format!("{} transaksi", rep.sales_count) testid="kpi-revenue" />
                            <KpiCard label="HPP (COGS)" value=MoneyIdr(rep.total_cogs_idr).format_idr() sub="Snapshot biaya historis".into() testid="kpi-cogs" />
                            <KpiCard label="Laba Kotor" value=MoneyIdr(rep.gross_profit_idr).format_idr() sub="Omzet - HPP".into() testid="kpi-gross-profit" />
                            <KpiCard label="Saldo Kas Outlet" value=MoneyIdr(rep.cash_balance_idr).format_idr() sub="Akun 1000 Kas".into() testid="kpi-cash" />
                            <KpiCard label="Nilai Persediaan" value=MoneyIdr(rep.inventory_value_idr).format_idr() sub="Akun 1200 Persediaan".into() testid="kpi-inventory" />
                        </div>

                        <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
                            <div class=format!("rounded-2xl border p-4 {tb_badge}") data-testid="trial-balance-card">
                                <div class="text-xs font-bold uppercase tracking-wider">"Verifikasi Neraca Saldo (Double-Entry)"</div>
                                <div class="mt-1 text-sm font-semibold tabular-nums">
                                    {if rep.trial_balance_balanced {
                                        format!("SEIMBANG · Debit {} = Kredit {}", MoneyIdr(rep.trial_balance_debit_idr).format_idr(), MoneyIdr(rep.trial_balance_credit_idr).format_idr())
                                    } else {
                                        "TIDAK SEIMBANG — PERLU AUDIT".to_string()
                                    }}
                                </div>
                            </div>
                            <div class=format!("rounded-2xl border p-4 {inv_badge}") data-testid="inventory-reconcile-card">
                                <div class="text-xs font-bold uppercase tracking-wider">"Rekonsiliasi Buku Mutasi Stok"</div>
                                <div class="mt-1 text-sm font-semibold tabular-nums">
                                    {if rep.inventory_ledger_reconciled {
                                        "TERREKONSILIASI · 0 selisih antara mutasi & saldo".to_string()
                                    } else {
                                        format!("{} SKU memiliki selisih buku mutasi", rep.inventory_discrepancy_count)
                                    }}
                                </div>
                            </div>
                        </div>

                        <section class="rounded-2xl border border-slate-200 bg-white overflow-hidden shadow-2xs">
                            <div class="px-5 py-3.5 border-b border-slate-100">
                                <h3 class="text-sm font-bold text-slate-900">"Neraca Akun (Chart of Accounts)"</h3>
                            </div>
                            <div class="overflow-x-auto">
                                <table class="w-full text-left text-xs">
                                    <thead class="bg-slate-50 uppercase text-slate-500">
                                        <tr>
                                            <th class="px-4 py-2">"Kode"</th>
                                            <th class="px-4 py-2">"Akun"</th>
                                            <th class="px-4 py-2">"Kategori"</th>
                                            <th class="px-4 py-2 text-right">"Debit"</th>
                                            <th class="px-4 py-2 text-right">"Kredit"</th>
                                            <th class="px-4 py-2 text-right">"Saldo Bersih"</th>
                                        </tr>
                                    </thead>
                                    <tbody class="divide-y divide-slate-100">
                                        {rep.accounts.into_iter().map(|a| view! {
                                            <tr>
                                                <td class="px-4 py-2 font-mono text-slate-600">{a.code}</td>
                                                <td class="px-4 py-2 font-medium text-slate-900">{a.name}</td>
                                                <td class="px-4 py-2 text-slate-500">{a.category}</td>
                                                <td class="px-4 py-2 text-right tabular-nums">{MoneyIdr(a.debit_total_idr).format_idr()}</td>
                                                <td class="px-4 py-2 text-right tabular-nums">{MoneyIdr(a.credit_total_idr).format_idr()}</td>
                                                <td class="px-4 py-2 text-right font-semibold tabular-nums">{MoneyIdr(a.net_balance_idr).format_idr()}</td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        </section>

                        <section class="rounded-2xl border border-slate-200 bg-white overflow-hidden shadow-2xs">
                            <div class="px-5 py-3.5 border-b border-slate-100">
                                <h3 class="text-sm font-bold text-slate-900">"Jurnal Keuangan Double-Entry (Immutable)"</h3>
                            </div>
                            <div class="divide-y divide-slate-100">
                                <For
                                    each=move || state.journals.get()
                                    key=|j| j.id.clone()
                                    children=move |j| {
                                        view! {
                                            <div class="p-4 space-y-2">
                                                <div class="flex items-center justify-between text-xs">
                                                    <div>
                                                        <span class="rounded bg-slate-100 px-1.5 py-0.5 font-mono font-semibold text-slate-700">{j.entry_type}</span>
                                                        <span class="ml-2 font-semibold text-slate-900">{j.description}</span>
                                                    </div>
                                                    <span class="text-slate-500 tabular-nums">{format_wib_timestamp(&j.created_at)}</span>
                                                </div>
                                                <div class="grid grid-cols-1 gap-1 pl-2 border-l-2 border-slate-200 text-xs">
                                                    {j.lines.into_iter().map(|l| view! {
                                                        <div class="flex justify-between tabular-nums">
                                                            <span class="text-slate-600">{format!("{} · {}", l.account_code, l.account_name)}</span>
                                                            <span>
                                                                {if l.debit_idr > 0 {
                                                                    format!("D {}", MoneyIdr(l.debit_idr).format_idr())
                                                                } else {
                                                                    format!("K {}", MoneyIdr(l.credit_idr).format_idr())
                                                                }}
                                                            </span>
                                                        </div>
                                                    }).collect_view()}
                                                </div>
                                            </div>
                                        }
                                    }
                                />
                            </div>
                        </section>
                    }.into_any()
                }
            }}
        </div>
    }
}

#[component]
fn KpiCard(label: &'static str, value: String, sub: String, testid: &'static str) -> impl IntoView {
    view! {
        <div class="rounded-2xl border border-slate-200 bg-white p-4 shadow-2xs" data-testid=testid>
            <div class="text-xs font-medium text-slate-500">{label}</div>
            <div class="mt-1.5 text-lg font-bold text-slate-900 tabular-nums">{value}</div>
            <div class="mt-1 text-[11px] text-slate-400">{sub}</div>
        </div>
    }
}

// ============================================================================
// E. Staff & Multi-Device Pairing Panel
// ============================================================================

#[component]
fn DevicesView() -> impl IntoView {
    let state = expect_context::<AppState>();
    let auth = state.auth.get_untracked();
    let role = auth.as_ref().map(|auth| auth.role);
    let can_manage_outlets = role == Some(Role::Owner);
    let current_outlet = auth
        .as_ref()
        .map(|auth| auth.outlet_id.clone())
        .unwrap_or_default();
    let current_outlet_name = auth.map(|auth| auth.outlet_name).unwrap_or_default();
    let outlets = RwSignal::new(Vec::<GrowthOutlet>::new());
    let selected_outlet = RwSignal::new(String::new());
    let staff_name = RwSignal::new(String::new());
    let staff_email = RwSignal::new(String::new());
    let staff_pw = RwSignal::new(String::new());
    let staff_role = RwSignal::new("cashier".to_string());
    let dev_name = RwSignal::new("Kasir Perangkat B".to_string());
    let busy = RwSignal::new(false);

    let on_add_staff = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let Some(auth) = state.auth.get_untracked() else {
            return;
        };
        if busy.get_untracked() || !browser_is_online() {
            return;
        }
        busy.set(true);
        let selected = selected_outlet.get_untracked();
        let req = CreateStaffDeviceRequest {
            outlet_id: (!selected.is_empty()).then_some(selected),
            name: staff_name.get_untracked(),
            email: staff_email.get_untracked(),
            password: staff_pw.get_untracked(),
            role: Role::parse(&staff_role.get_untracked()).unwrap_or(Role::Cashier),
            device_name: dev_name.get_untracked(),
        };
        spawn_local(async move {
            let res = api::pair_staff_device(&auth.token, &req).await;
            busy.set(false);
            match res {
                Ok(paired) => {
                    staff_name.set(String::new());
                    staff_email.set(String::new());
                    staff_pw.set(String::new());
                    state.notify(
                        format!(
                            "Akun {} ({}) siap masuk di {}.",
                            paired.user_name,
                            paired.role.as_str(),
                            paired.outlet_name
                        ),
                        false,
                    );
                }
                Err(e) => state.notify(e.display_message(), true),
            }
        });
    };

    view! {
        <div class="grid items-start gap-4 lg:grid-cols-2">
        {can_manage_outlets.then(||view! {<devices::OutletSetup outlets=outlets selected=selected_outlet />})}
        <section class="max-w-xl rounded-2xl border border-slate-200 bg-white p-6 shadow-2xs space-y-4">
            <div>
                <h2 class="text-base font-bold text-slate-900">"Tambah Akun Karyawan & Perangkat Outlet"</h2>
                <p class="text-xs text-slate-500 mt-1">
                    "Staf masuk ke POS dengan akun sendiri. Peran staf menentukan akses di outlet yang dipilih."
                </p>
            </div>
            <form class="space-y-3" on:submit=on_add_staff>
                {can_manage_outlets.then(||view! {
                    <label class="grid gap-1 text-sm">"Outlet penempatan"
                        <select class="min-h-11 rounded-xl border border-slate-300 bg-white px-3"
                            prop:value=move ||selected_outlet.get()
                            on:change=move |event|selected_outlet.set(event_target_value(&event))>
                            <option value="">{current_outlet_name}</option>
                            {move ||outlets.get().into_iter().filter(|outlet|outlet.id!=current_outlet)
                                .map(|outlet| {
                                    let selected_id=outlet.id.clone();
                                    view! {<option value=outlet.id prop:selected=move ||selected_outlet.get()==selected_id>{outlet.name}</option>}
                                }).collect_view()}
                        </select>
                    </label>
                })}
                <input
                    type="text"
                    required=true
                    placeholder="Nama Karyawan (cth: Sari Kasir)"
                    class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                    prop:value=move || staff_name.get()
                    on:input=move |ev| staff_name.set(event_target_value(&ev))
                />
                <input
                    type="email"
                    required=true
                    placeholder="Email Karyawan"
                    class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                    prop:value=move || staff_email.get()
                    on:input=move |ev| staff_email.set(event_target_value(&ev))
                />
                <input
                    type="password"
                    required=true
                    minlength="8"
                    placeholder="Kata Sandi (min. 8 karakter)"
                    class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                    prop:value=move || staff_pw.get()
                    on:input=move |ev| staff_pw.set(event_target_value(&ev))
                />
                <div class="grid grid-cols-2 gap-3">
                    <select
                        class="rounded-xl border border-slate-300 px-3 py-2 text-sm bg-white"
                        aria-label="Peran staf"
                        prop:value=move || staff_role.get()
                        on:change=move |ev| staff_role.set(event_target_value(&ev))
                    >
                        <option value="cashier">"Kasir (Cashier)"</option>
                        <option value="supervisor">"Supervisor"</option>
                        <option value="outlet_manager">"Manajer Outlet"</option>
                        {matches!(role, Some(Role::Owner | Role::Admin)).then(||view! {<option value="finance">"Keuangan (Finance)"</option>})}
                    </select>
                    <input
                        type="text"
                        required=true
                        placeholder="Label Perangkat"
                        class="rounded-xl border border-slate-300 px-3 py-2 text-sm"
                        prop:value=move || dev_name.get()
                        on:input=move |ev| dev_name.set(event_target_value(&ev))
                    />
                </div>
                <button
                    type="submit"
                    disabled=move || busy.get()
                    class="w-full rounded-xl bg-teal-700 py-2.5 text-sm font-semibold text-white hover:bg-teal-800 disabled:opacity-50"
                >
                    {move || if busy.get() { "Membuat Akun..." } else { "Buat Akun Karyawan Outlet" }}
                </button>
            </form>
        </section>
        </div>
    }
}

// ============================================================================
// F. Connect Your AI (Personal Merchant MCP + UU PDP Data Preferences)
// ============================================================================

#[component]
fn ConnectAiView() -> impl IntoView {
    let state = expect_context::<AppState>();
    let connections = RwSignal::new(Vec::<api::McpConnectionItem>::new());
    let analytics_opt_in = RwSignal::new(false);
    let ai_opt_in = RwSignal::new(false);
    let loading = RwSignal::new(false);

    let origin = web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_default();
    let mcp_endpoint = format!("{origin}/mcp");

    let load_conns = move || {
        let Some(auth) = state.auth.get_untracked() else {
            return;
        };
        loading.set(true);
        spawn_local(async move {
            if let Ok(list) = api::fetch_mcp_connections(&auth.token).await {
                connections.set(list);
            }
            loading.set(false);
        });
    };

    Effect::new(move |_| {
        load_conns();
    });

    view! {
        <div class="space-y-6">
            <section class="rounded-2xl border border-slate-200 bg-white p-6 shadow-2xs space-y-3">
                <div class="flex flex-wrap items-center justify-between gap-2">
                    <div>
                        <h2 class="text-base font-bold text-slate-900">"Hubungkan AI Anda (Personal Merchant MCP)"</h2>
                        <p class="text-xs text-slate-500 mt-0.5">
                            "Hubungkan klien AI eksternal yang mendukung Model Context Protocol menggunakan OAuth 2.1 + PKCE S256 dan scope baca-saja minimum."
                        </p>
                    </div>
                    <button
                        type="button"
                        class="rounded-lg border border-slate-200 px-3 py-1.5 text-xs font-semibold hover:bg-slate-50"
                        on:click=move |_| load_conns()
                    >"Muat Ulang"</button>
                </div>
                <div class="rounded-xl bg-slate-50 border border-slate-200 p-4 text-xs space-y-1.5 font-mono">
                    <div><span class="text-slate-500">"MCP Endpoint: "</span><span class="font-semibold text-teal-800" data-testid="mcp-endpoint-url">{mcp_endpoint}</span></div>
                    <div><span class="text-slate-500">"OAuth Discovery: "</span><span>{format!("{origin}/.well-known/oauth-protected-resource")}</span></div>
                    <div class="font-sans text-slate-600 pt-1">
                        "Prinsip keamanan: Akses MCP dibatasi oleh persimpangan peran akun Anda dan scope yang disetujui; kasir tidak dapat menaikkan hak akses keuangan, dan AI tidak dapat mengeksekusi SQL mentah atau mengubah jurnal keuangan."
                    </div>
                </div>
            </section>

            <section class="rounded-2xl border border-slate-200 bg-white overflow-hidden shadow-2xs">
                <div class="px-5 py-3.5 border-b border-slate-100 flex items-center justify-between">
                    <h3 class="text-sm font-bold text-slate-900">"Koneksi Klien AI Aktif & Riwayat"</h3>
                    <span class="text-xs text-slate-500 tabular-nums">{move || format!("{} koneksi", connections.get().len())}</span>
                </div>
                <div class="divide-y divide-slate-100" data-testid="mcp-connections-list">
                    {move || {
                        let list = connections.get();
                        if loading.get() {
                            view! { <div class="p-6 text-xs text-slate-500">"Memuat koneksi MCP..."</div> }.into_any()
                        } else if list.is_empty() {
                            view! {
                                <div class="p-6 text-xs text-slate-500">
                                    "Belum ada klien AI yang terhubung ke outlet ini. Gunakan endpoint OAuth PKCE di atas pada klien MCP yang didukung."
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <For
                                    each=move || connections.get()
                                    key=|c| format!("{}-{:?}-{}", c.id, c.revoked_at, c.call_count)
                                    children=move |c| {
                                        let cid = c.id.clone();
                                        let is_revoked = c.revoked_at.is_some();
                                        view! {
                                            <div class="p-4 flex flex-wrap items-center justify-between gap-3 text-xs">
                                                <div class="space-y-1">
                                                    <div class="font-bold text-slate-900">
                                                        {c.client_name.clone()}
                                                        {if is_revoked {
                                                            view! { <span class="ml-2 rounded bg-rose-100 px-1.5 py-0.5 text-rose-800">"DICABUT"</span> }.into_any()
                                                        } else {
                                                            view! { <span class="ml-2 rounded bg-emerald-100 px-1.5 py-0.5 text-emerald-800">"AKTIF"</span> }.into_any()
                                                        }}
                                                    </div>
                                                    <div class="text-slate-500 font-mono">{format!("Scopes: {}", c.granted_scopes.join(", "))}</div>
                                                    <div class="text-slate-400 tabular-nums">{format!("Pemanggilan: {}/{} · Berlaku s/d {}", c.call_count, c.daily_limit, format_wib_timestamp(&c.expires_at))}</div>
                                                </div>
                                                {(!is_revoked).then(|| view! {
                                                    <button
                                                        type="button"
                                                        class="rounded-lg border border-rose-200 px-3 py-1.5 font-semibold text-rose-700 hover:bg-rose-50"
                                                        on:click=move |_| {
                                                            let Some(auth) = state.auth.get_untracked() else { return; };
                                                            let id_c = cid.clone();
                                                            spawn_local(async move {
                                                                match api::revoke_mcp_connection(&auth.token, &id_c).await {
                                                                    Ok(_) => {
                                                                        state.notify("Koneksi AI dicabut seketika", false);
                                                                        if let Ok(updated) = api::fetch_mcp_connections(&auth.token).await {
                                                                            connections.set(updated);
                                                                        }
                                                                    }
                                                                    Err(e) => state.notify(e.display_message(), true),
                                                                }
                                                            });
                                                        }
                                                    >"Cabut Akses"</button>
                                                })}
                                            </div>
                                        }
                                    }
                                />
                            }.into_any()
                        }
                    }}
                </div>
            </section>

            <section class="rounded-2xl border border-slate-200 bg-white p-6 shadow-2xs space-y-3">
                <h3 class="text-sm font-bold text-slate-900">"Preferensi Tata Kelola Data Merchant (UU PDP)"</h3>
                <p class="text-xs text-slate-500">
                    "Anda mengendalikan secara penuh apakah data agregat non-identitas bisnis Anda ikut serta dalam riset tren pasar dan benchmark sektor (dengan small-cell suppression minimal 5 merchant)."
                </p>
                <div class="space-y-2 text-xs text-slate-700">
                    <label class="flex items-center gap-2 cursor-pointer">
                        <input type="checkbox" class="h-4 w-4 accent-teal-700" prop:checked=move || analytics_opt_in.get() on:change=move |ev| analytics_opt_in.set(event_target_checked(&ev)) />
                        <span>"Izinkan keikutsertaan dalam Benchmark & Tren Pasar Agregat Anonim (Opt-In)"</span>
                    </label>
                    <label class="flex items-center gap-2 cursor-pointer">
                        <input type="checkbox" class="h-4 w-4 accent-teal-700" prop:checked=move || ai_opt_in.get() on:change=move |ev| ai_opt_in.set(event_target_checked(&ev)) />
                        <span>"Aktifkan ringkasan analitik AI opsional di Business OS"</span>
                    </label>
                </div>
                <button
                    type="button"
                    class="rounded-xl bg-teal-700 px-4 py-2 text-xs font-semibold text-white hover:bg-teal-800"
                    on:click=move |_| {
                        let Some(auth) = state.auth.get_untracked() else { return; };
                        let a_opt = analytics_opt_in.get_untracked();
                        let ai_opt = ai_opt_in.get_untracked();
                        spawn_local(async move {
                            match api::update_data_preferences(&auth.token, a_opt, ai_opt).await {
                                Ok(_) => state.notify("Preferensi privasi & tata kelola data diperbarui", false),
                                Err(e) => state.notify(e.display_message(), true),
                            }
                        });
                    }
                >"Simpan Preferensi Data"</button>
            </section>
        </div>
    }
}

// ============================================================================
// Printable Receipt Modal (Decoupled from Transaction Persistence)
// ============================================================================

#[component]
fn ReceiptModal() -> impl IntoView {
    let state = expect_context::<AppState>();
    view! {
        {move || state.receipt_modal.get().map(|tx| {
            let merchant_name = state
                .auth
                .get_untracked()
                .map(|a| a.merchant_name)
                .unwrap_or_else(|| "New System POS".into());
            let outlet_name = state
                .auth
                .get_untracked()
                .map(|a| a.outlet_name)
                .unwrap_or_default();
            let sync_label = match tx.sync_state {
                OfflineTxState::CloudConfirmed => "Terkonfirmasi Cloud",
                OfflineTxState::ReconciliationRequired => "Tersimpan (Perlu Rekonsiliasi Stok)",
                _ => "Tersimpan Lokal · Menunggu Sinkronisasi Cloud",
            };
            view! {
                <div class="fixed inset-0 z-50 bg-slate-900/50 flex items-center justify-center p-4" data-testid="receipt-modal">
                    <div class="w-full max-w-sm rounded-2xl bg-white shadow-xl overflow-hidden">
                        <div id="newsystem-pos-printable-receipt" class="p-6 space-y-4 font-mono text-xs text-slate-800">
                            <div class="text-center border-b border-dashed border-slate-300 pb-3">
                                <div class="text-sm font-bold text-slate-900">{merchant_name}</div>
                                <div class="text-slate-500">{outlet_name}</div>
                                <div class="mt-1 font-semibold" data-testid="receipt-number">{tx.receipt_number.clone()}</div>
                                <div class="text-[11px] text-slate-500">{format_wib_timestamp(&tx.client_created_at)}</div>
                            </div>

                            <div class="space-y-1.5 border-b border-dashed border-slate-300 pb-3">
                                {tx.items.iter().map(|it| view! {
                                    <div class="flex justify-between gap-2">
                                        <div>
                                            <div class="font-semibold">{it.name.clone()}</div>
                                            <div class="text-[11px] text-slate-500">
                                                {format!("{} {} × {}", QuantityMilli(it.quantity_milli).format_display(), it.unit, MoneyIdr(it.unit_price_idr).format_idr())}
                                            </div>
                                        </div>
                                        <div class="tabular-nums font-semibold">{MoneyIdr(it.line_total_idr).format_idr()}</div>
                                    </div>
                                }).collect_view()}
                            </div>

                            <div class="space-y-1 tabular-nums">
                                <div class="flex justify-between">
                                    <span>"Subtotal"</span>
                                    <span>{MoneyIdr(tx.subtotal_idr).format_idr()}</span>
                                </div>
                                {(tx.discount_idr>0).then(||view!{<div class="flex justify-between"><span>"Diskon"</span><span>{MoneyIdr(tx.discount_idr).format_idr()}</span></div>})}
                                {(tx.tax_idr > 0).then(|| view! {
                                    <div class="flex justify-between">
                                        <span>"Pajak"</span>
                                        <span>{MoneyIdr(tx.tax_idr).format_idr()}</span>
                                    </div>
                                })}
                                <div class="flex justify-between text-sm font-bold text-slate-900 pt-1 border-t border-slate-200">
                                    <span>"TOTAL"</span>
                                    <span>{MoneyIdr(tx.grand_total_idr).format_idr()}</span>
                                </div>
                                {tx.bank_tender.clone().map(|tender| view! {
                                    <div class="space-y-1">
                                        <div class="flex justify-between"><span>{match tender.full_method{_ if tender.reference.starts_with("NS:")=>"Pelunasan DP",Some(PaymentMethod::QrisStaticManual)=>"QRIS (manual)",Some(PaymentMethod::Card)=>"Kartu (manual)",Some(PaymentMethod::EWallet)=>"Dompet digital (manual)",_=>"Transfer bank (manual)"}}</span>
                                            <span>{MoneyIdr(tender.amount_idr).format_idr()}</span></div>
                                        <div class="text-[11px] text-slate-600 break-words">{tender.reference}</div>
                                    </div>
                                })}
                                {tx.bank_refund_reference.clone().map(|reference| view! {
                                    <p class="text-[11px] text-slate-600 break-words">"Referensi refund " {reference}</p>
                                })}
                                <div class="flex justify-between">
                                    <span>"Tunai"</span>
                                    <span>{MoneyIdr(tx.cash_tendered_idr).format_idr()}</span>
                                </div>
                                <div class="flex justify-between">
                                    <span>"Kembalian"</span>
                                    <span>{MoneyIdr(tx.change_idr).format_idr()}</span>
                                </div>
                            </div>

                            <div class="border-t border-dashed border-slate-300 pt-2 text-center text-[11px] space-y-1">
                                <div class="font-semibold text-emerald-700">
                                    {match tx.payment_verification {
                                        PaymentVerificationState::Refunded => "Dana telah dikembalikan",
                                        PaymentVerificationState::ManuallyConfirmed => "Pembayaran dikonfirmasi manual",
                                        _ => "Pembayaran Tunai: LUNAS",
                                    }}
                                </div>
                                <div class="text-slate-500" data-testid="receipt-sync-status">{format!("Status Sync: {sync_label}")}</div>
                            </div>
                        </div>

                        <div class="bg-slate-50 px-4 py-3 flex flex-wrap items-center justify-end gap-2 border-t border-slate-200">
                            <button type="button" class="text-xs font-semibold" data-thermal="true">"Thermal Android"</button>
                            <button
                                type="button"
                                class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-semibold text-slate-700 hover:bg-white"
                                on:click=move |_| {
                                    if let Some(w) = web_sys::window() {
                                        let _ = w.print();
                                    }
                                }
                            >"Cetak Struk"</button>
                            <button class="rounded-lg border p-2 text-xs" data-share="receipt">"Bagikan"</button>
                            <button
                                type="button"
                                data-testid="btn-close-receipt"
                                class="rounded-lg bg-teal-700 px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-teal-800"
                                on:click=move |_| state.receipt_modal.set(None)
                            >"Selesai"</button>
                        </div>
                    </div>
                </div>
            }
        })}
    }
}
