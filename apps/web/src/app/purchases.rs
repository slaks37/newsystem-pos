mod intake;

use intake::{ReceiptCapture, SupplierCodeEditor};
use leptos::prelude::*;
use newsystem_pos_domain::{parse_stocktake_quantity, validate_purchase_lines, MAX_PURCHASE_LINES};
use newsystem_pos_shared_types::{
    new_uuid_v7, CreatePurchase, MoneyIdr, PurchaseLineInput, PurchaseOrder, PurchasePage,
    PurchaseStatus, QuantityMilli, ReceivePurchase, SupplierPage, SyncOperatingMode,
    UpdatePurchaseStatus,
};
use wasm_bindgen_futures::spawn_local;

use crate::api::{self, ApiError};

use super::{browser_is_online, refresh_cloud_views, AppState};

const FIELD: &str = "min-w-0 rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm";
const BUTTON: &str =
    "rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium disabled:opacity-50";
const PRIMARY: &str =
    "rounded-lg bg-teal-800 px-3 py-2 text-sm font-semibold text-white disabled:opacity-50";

#[derive(Clone, Copy)]
struct Workspace {
    app: AppState,
    orders: RwSignal<Option<PurchasePage>>,
    due_only: RwSignal<bool>,
    selected: RwSignal<Option<PurchaseOrder>>,
    busy: RwSignal<bool>,
    pending: RwSignal<Option<(String, String)>>,
    receipt_attempt: RwSignal<Option<(String, [String; 3])>>,
}

impl Workspace {
    fn refresh(self, cursor: Option<String>) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        let by_due_date = self.due_only.get_untracked();
        spawn_local(async move {
            let result = api::purchase_orders(&auth.token, cursor.as_deref(), by_due_date).await;
            if self.due_only.try_get_untracked() != Some(by_due_date) {
                return;
            }
            match result {
                Ok(mut page) => self.orders.update(|current| {
                    if cursor.is_some() {
                        if let Some(mut preceding) = current.take() {
                            preceding.orders.append(&mut page.orders);
                            page.orders = preceding.orders;
                        }
                    }
                    *current = Some(page);
                }),
                Err(error) => self.app.notify(error.display_message(), true),
            }
        });
    }

    fn select(self, id: String) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        self.busy.set(true);
        spawn_local(async move {
            match api::get_purchase(&auth.token, &id).await {
                Ok(order) => self.selected.set(Some(order)),
                Err(error) => self.app.notify(error.display_message(), true),
            }
            self.busy.set(false);
        });
    }

    fn available(self) -> bool {
        !self.busy.get_untracked() && browser_is_online()
    }

    fn disabled(self) -> bool {
        self.busy.get() || matches!(self.app.sync_mode.get(), SyncOperatingMode::Offline)
    }

    fn request_key(self, fingerprint: String) -> String {
        if let Some((previous, key)) = self.pending.get_untracked() {
            if previous == fingerprint {
                return key;
            }
        }
        let key = new_uuid_v7();
        self.pending.set(Some((fingerprint, key.clone())));
        key
    }

    fn complete(self, result: Result<PurchaseOrder, ApiError>) {
        match result {
            Ok(order) => {
                let received = order.summary.status == PurchaseStatus::Received;
                self.selected.set(Some(order));
                self.pending.set(None);
                self.receipt_attempt.set(None);
                self.refresh(None);
                if received {
                    if let Some(auth) = self.app.auth.get_untracked() {
                        refresh_cloud_views(self.app, auth);
                    }
                }
            }
            Err(error) => self.app.notify(error.display_message(), true),
        }
        self.busy.set(false);
    }

    fn create(self, supplier_id: String, note: String, lines: Vec<PurchaseLineInput>) {
        if !self.available() {
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        let idempotency_key =
            self.request_key(serde_json::json!([&supplier_id, &note, &lines]).to_string());
        self.busy.set(true);
        spawn_local(async move {
            self.complete(
                api::create_purchase(
                    &auth.token,
                    &CreatePurchase {
                        idempotency_key,
                        supplier_id,
                        note,
                        lines,
                    },
                )
                .await,
            );
        });
    }

    fn receive_scanned(
        self,
        supplier_id: String,
        note: String,
        lines: Vec<PurchaseLineInput>,
        reference: String,
        due_on: Option<String>,
    ) {
        let Some(auth) = self.app.auth.get_untracked().filter(|auth| {
            self.available() && newsystem_pos_domain::can_approve_purchase(auth.role)
        }) else {
            return;
        };
        let fingerprint =
            serde_json::json!([&supplier_id, &note, &lines, &reference, &due_on]).to_string();
        let [create_key, approve_key, receive_key] = match self.receipt_attempt.get_untracked() {
            Some((previous, keys)) if previous == fingerprint => keys,
            _ => {
                let keys = [new_uuid_v7(), new_uuid_v7(), new_uuid_v7()];
                self.receipt_attempt.set(Some((fingerprint, keys.clone())));
                keys
            }
        };
        self.busy.set(true);
        spawn_local(async move {
            let result = async {
                let mut order = api::create_purchase(
                    &auth.token,
                    &CreatePurchase {
                        idempotency_key: create_key,
                        supplier_id,
                        note,
                        lines,
                    },
                )
                .await?;
                if order.summary.status == PurchaseStatus::Draft {
                    order = api::purchase_command(
                        &auth.token,
                        &order.summary.id,
                        "approve",
                        &UpdatePurchaseStatus {
                            idempotency_key: approve_key,
                            revision: order.summary.revision,
                        },
                    )
                    .await?;
                }
                let revision = if order.summary.status == PurchaseStatus::Received {
                    order.summary.revision - 1
                } else {
                    order.summary.revision
                };
                api::purchase_command(
                    &auth.token,
                    &order.summary.id,
                    "receive",
                    &ReceivePurchase {
                        expected: UpdatePurchaseStatus {
                            idempotency_key: receive_key,
                            revision,
                        },
                        document_reference: reference,
                        due_on,
                        prevent_duplicate_reference: true,
                    },
                )
                .await
            }
            .await;
            if result.is_err() {
                self.refresh(None);
            }
            self.complete(result);
        });
    }

    fn transition(
        self,
        order: PurchaseOrder,
        action: &'static str,
        reference: Option<(String, Option<String>)>,
    ) {
        if !self.available() {
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        let id = order.summary.id;
        let revision = order.summary.revision;
        let idempotency_key =
            self.request_key(serde_json::json!([action, &id, revision, &reference]).to_string());
        let expected = UpdatePurchaseStatus {
            idempotency_key,
            revision,
        };
        self.busy.set(true);
        spawn_local(async move {
            let result = match reference {
                Some((document_reference, due_on)) => {
                    api::purchase_command(
                        &auth.token,
                        &id,
                        action,
                        &ReceivePurchase {
                            expected,
                            document_reference,
                            due_on,
                            prevent_duplicate_reference: false,
                        },
                    )
                    .await
                }
                None => api::purchase_command(&auth.token, &id, action, &expected).await,
            };
            self.complete(result);
        });
    }
}

fn status_label(status: PurchaseStatus) -> &'static str {
    match status {
        PurchaseStatus::Draft => "Draf",
        PurchaseStatus::Approved => "Disetujui",
        PurchaseStatus::Received => "Barang diterima",
        PurchaseStatus::Cancelled => "Dibatalkan",
    }
}

#[component]
pub(super) fn PurchasesView(can_edit: bool, can_approve: bool) -> impl IntoView {
    let workspace = Workspace {
        app: expect_context::<AppState>(),
        orders: RwSignal::new(None),
        due_only: RwSignal::new(false),
        selected: RwSignal::new(None),
        busy: RwSignal::new(false),
        pending: RwSignal::new(None),
        receipt_attempt: RwSignal::new(None),
    };
    Effect::new(move |_| workspace.refresh(None));
    view! {
        <section class="space-y-4" aria-labelledby="purchases-title">
            <header class="flex flex-wrap items-center justify-between gap-2">
                <h1 id="purchases-title" class="text-xl font-bold">"Pembelian"</h1>
                {can_edit.then(|| view! {
                    <button type="button" class=BUTTON disabled=move || workspace.busy.get()
                        on:click=move |_| workspace.selected.set(None)>"Pesanan baru"</button>
                })}
            </header>
            <div class="grid items-start gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                <section aria-label="Riwayat pesanan" class="order-last lg:order-first rounded-xl border border-slate-200 bg-white p-4">
                    <label class="flex items-center gap-2 pb-2 text-sm">
                        <input type="checkbox" disabled=move || workspace.busy.get()
                            on:change=move |event| {
                                workspace.due_only.set(event_target_checked(&event));
                                workspace.orders.set(None);
                                workspace.refresh(None);
                            } />"Jatuh tempo pemasok"
                    </label>
                    {move || workspace.orders.get().map(|page| view! {
                        <p class:hidden=!page.orders.is_empty() class="text-sm text-slate-600">"Belum ada pesanan pembelian."</p>
                        <ul class="divide-y divide-slate-100">
                            {page.orders.into_iter().map(|item| view! {
                                <li>
                                    <button type="button" class="flex w-full flex-wrap justify-between gap-1 py-3 text-left text-sm"
                                        disabled=move || workspace.busy.get()
                                        on:click=move |_| workspace.select(item.id.clone())>
                                        <span><strong>{item.supplier_name}</strong><br />{item.note}
                                            {item.due_on.map(|day| view! {<><br />{format!("Jatuh tempo {day}")}</>})}
                                        </span>
                                        <span>{status_label(item.status)}<br />{MoneyIdr(item.total_idr).format_idr()}</span>
                                    </button>
                                </li>
                            }).collect_view()}
                        </ul>
                        {page.next_before.map(|cursor| view! {
                            <button type="button" class=BUTTON on:click=move |_| workspace.refresh(Some(cursor.clone()))>
                                "Muat pesanan berikutnya"
                            </button>
                        })}
                    })}
                </section>
                {move || match workspace.selected.get() {
                    Some(order) => view! { <PurchaseDetail workspace=workspace order=order can_edit=can_edit can_approve=can_approve /> }.into_any(),
                    None if can_edit => view! { <PurchaseDraft workspace=workspace can_approve=can_approve /> }.into_any(),
                    None => view! { <p class="text-sm text-slate-600">"Pilih pesanan untuk melihat detail."</p> }.into_any(),
                }}
            </div>
        </section>
    }
}

#[derive(Clone)]
struct DraftLine {
    key: String,
    product_id: RwSignal<String>,
    quantity: RwSignal<String>,
    cost: RwSignal<String>,
    source_code: Option<String>,
}

impl DraftLine {
    fn new() -> Self {
        Self {
            key: new_uuid_v7(),
            product_id: RwSignal::new(String::new()),
            quantity: RwSignal::new("1".into()),
            cost: RwSignal::new(String::new()),
            source_code: None,
        }
    }

    fn input(&self) -> Option<PurchaseLineInput> {
        Some(PurchaseLineInput {
            product_id: self.product_id.get_untracked(),
            quantity_milli: parse_stocktake_quantity(&self.quantity.get_untracked())?,
            unit_cost_idr: self.cost.get_untracked().trim().parse().ok()?,
        })
    }
}

#[component]
fn PurchaseDraft(workspace: Workspace, can_approve: bool) -> impl IntoView {
    let supplier_id = RwSignal::new(String::new());
    let supplier_query = RwSignal::new(String::new());
    let supplier_results = RwSignal::new(None::<SupplierPage>);
    let draft_note = RwSignal::new(String::new());
    let rows = RwSignal::new(vec![DraftLine::new()]);
    let scanned = RwSignal::new(false);
    let reading = RwSignal::new(false);
    let reference = RwSignal::new(String::new());
    let due = RwSignal::new(String::new());
    let get_lines = move || {
        let Some(lines) = rows.with(|items| {
            items
                .iter()
                .map(DraftLine::input)
                .collect::<Option<Vec<_>>>()
        }) else {
            workspace
                .app
                .notify("Periksa kuantitas dan biaya per unit.", true);
            return None;
        };
        if let Err(error) = validate_purchase_lines(&lines) {
            workspace.app.notify(error.to_string(), true);
            return None;
        }
        Some(lines)
    };
    let search = move || {
        let query = supplier_query.get_untracked();
        let Some(auth) = workspace.app.auth.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match api::list_suppliers(&auth.token, &query, "active", None).await {
                Ok(page) => {
                    if !page
                        .suppliers
                        .iter()
                        .any(|row| row.id == supplier_id.get_untracked())
                    {
                        supplier_id.set(String::new());
                    }
                    supplier_results.set(Some(page));
                }
                Err(error) => workspace.app.notify(error.display_message(), true),
            }
        });
    };
    Effect::new(move |_| search());
    view! {
        <form class="space-y-3 rounded-xl border border-slate-200 bg-white p-4"
            on:submit=move |event| {
                event.prevent_default();
                let Some(lines) = get_lines() else { return };
                workspace.create(supplier_id.get_untracked(), draft_note.get_untracked(), lines);
            }>
            <h2 class="font-semibold">"Pesanan baru"</h2>
            <p class="text-sm">"Untuk kulakan, pilih pemasok, foto nota, lalu periksa barang sebelum stok ditambah."</p>
            <fieldset disabled=move || workspace.disabled() || reading.get() class="space-y-3">
                <div class="flex flex-wrap items-end gap-2">
                    <label class="grid flex-1 gap-1 text-sm">"Cari pemasok aktif"
                        <input type="search" class=FIELD maxlength="100" on:input=move |event| supplier_query.set(event_target_value(&event)) />
                    </label>
                    <button type="button" class=BUTTON on:click=move |_| search()>"Cari"</button>
                </div>
                <label for="purchase-supplier" class="grid gap-1 text-sm">"Pemasok"
                    <select id="purchase-supplier" data-testid="purchase-supplier" class=FIELD required prop:value=move || supplier_id.get()
                        on:change=move |event| {
                            supplier_id.set(event_target_value(&event));
                            scanned.set(false);
                            if rows.with(|items| items.iter().any(|item| item.source_code.is_some())) {
                                rows.set(vec![DraftLine::new()]);
                            }
                        }>
                        <option value="">"Pilih pemasok"</option>
                        {move || supplier_results.get().into_iter().flat_map(|page| page.suppliers).map(|item| view! {
                            <option value=item.id>{format!("{} · {}", item.code, item.contact.name)}</option>
                        }).collect_view()}
                    </select>
                </label>
                {move || supplier_results.get().filter(|page| page.next_after_code.is_some()).map(|_| view! {
                    <p class="text-sm text-slate-600">"Gunakan nama atau kode untuk mempersempit hasil pemasok."</p>
                })}
                <SupplierCodeEditor app=workspace.app supplier=supplier_id />
                <ReceiptCapture app=workspace.app supplier=supplier_id rows=rows scanned=scanned reading=reading />
                <label class="grid gap-1 text-sm">"Catatan pesanan"
                    <input class=FIELD required maxlength="300" on:input=move |event| draft_note.set(event_target_value(&event)) />
                </label>
                <For each=move || rows.get() key=|line| line.key.clone() let:line>
                    <DraftProduct line=line rows=rows app=workspace.app />
                </For>
                <Show when=move || can_approve && scanned.get()>
                    <label class="grid gap-1 text-sm">"Nomor nota pemasok"
                        <input class=FIELD maxlength="120" prop:value=move || reference.get()
                            on:input=move |event| reference.set(event_target_value(&event)) />
                    </label>
                    <label class="grid gap-1 text-sm">"Jatuh tempo pembayaran pemasok"
                        <input type="date" class=FIELD prop:value=move || due.get()
                            on:input=move |event| due.set(event_target_value(&event)) />
                    </label>
                    <button type="button" class=PRIMARY on:click=move |_| {
                        let reference = reference.get_untracked().trim().to_owned();
                        let supplier = supplier_id.get_untracked();
                        if supplier.is_empty() || reference.is_empty() {
                            workspace.app.notify("Pilih pemasok dan isi nomor nota sebelum memperbarui stok.", true);
                            return;
                        }
                        let Some(lines) = get_lines() else { return };
                        let note = draft_note.get_untracked();
                        let note = if note.trim().is_empty() { format!("Penerimaan nota {reference}") } else { note };
                        workspace.receive_scanned(supplier, note, lines, reference,
                            Some(due.get_untracked()).filter(|day| !day.is_empty()));
                    }>"Konfirmasi nota dan terima stok"</button>
                </Show>
                <div class="flex flex-wrap gap-2">
                    <button type="button" class=BUTTON disabled=move || rows.with(|rows| rows.len() >= MAX_PURCHASE_LINES)
                        on:click=move |_| rows.update(|rows| rows.push(DraftLine::new()))>"Tambah produk"</button>
                    <button type="submit" class=PRIMARY>"Simpan draf"</button>
                </div>
            </fieldset>
        </form>
    }
}

#[component]
fn DraftProduct(line: DraftLine, rows: RwSignal<Vec<DraftLine>>, app: AppState) -> impl IntoView {
    let product_field = format!("purchase-product-{}", line.key);
    let labelled_product_field = product_field.clone();
    let key = line.key;
    let from_photo = line.source_code.is_some();
    view! {
        <fieldset class="grid grid-cols-2 gap-2 rounded-lg bg-slate-50 p-3" aria-label="Baris pembelian">
            {line.source_code.map(|code| view! {<p class="col-span-2 text-sm text-slate-600">{format!("Kode pada nota {code}")}</p>})}
            <label for=labelled_product_field class="col-span-2 grid gap-1 text-sm">"Produk"
                <select id=product_field data-testid="purchase-product" class=FIELD required prop:value=move || line.product_id.get()
                    on:change=move |event| {
                        let id = event_target_value(&event);
                        if !from_photo || line.cost.with_untracked(|value| value.is_empty()) {
                            line.cost.set(app.products.with_untracked(|products| {
                            products.iter().find(|product| product.id == id)
                                .map(|product| product.cost_idr.to_string()).unwrap_or_default()
                            }));
                        }
                        line.product_id.set(id);
                    }>
                    <option value="">"Pilih produk"</option>
                    {move || app.products.get().into_iter().filter(|product| !product.is_service && product.active).map(|product| view! {
                        <option value=product.id.clone() selected=line.product_id.with_untracked(|id| id == &product.id)>
                            {format!("{} · {}", product.sku, product.name)}
                        </option>
                    }).collect_view()}
                </select>
            </label>
            <label class="grid gap-1 text-sm">"Kuantitas"
                <input class=FIELD inputmode="decimal" maxlength="16" required prop:value=move || line.quantity.get()
                    on:input=move |event| line.quantity.set(event_target_value(&event)) />
            </label>
            <label class="grid gap-1 text-sm">"Biaya satuan (Rp)"
                <input class=FIELD inputmode="numeric" maxlength="13" required prop:value=move || line.cost.get()
                    on:input=move |event| line.cost.set(event_target_value(&event)) />
            </label>
            {move ||if from_photo {app.products.with(|products|{
                let id=line.product_id.get();
                let p=products.iter().find(|p|p.id==id)?;
                let qty=newsystem_pos_domain::parse_stocktake_quantity(&line.quantity.get())?;
                Some(view!{<p class="col-span-2 text-sm text-teal-800">{format!("Stok {} + {} → {} {}",QuantityMilli(p.stock_milli).format_display(),QuantityMilli(qty).format_display(),QuantityMilli(p.stock_milli.checked_add(qty)?).format_display(),p.unit)}</p>})
            })}else{None}}
            <button type="button" class="justify-self-start text-sm font-medium text-teal-800 disabled:opacity-50"
                disabled=move || rows.with(|rows| rows.len() <= 1)
                on:click=move |_| rows.update(|rows| rows.retain(|row| row.key != key))>"Hapus produk"</button>
        </fieldset>
    }
}

#[component]
fn PurchaseDetail(
    workspace: Workspace,
    order: PurchaseOrder,
    can_edit: bool,
    can_approve: bool,
) -> impl IntoView {
    let status = order.summary.status;
    let approve = order.clone();
    let cancel = order.clone();
    let receive = order.clone();
    let reference = RwSignal::new(String::new());
    let due = RwSignal::new(String::new());
    view! {
        <section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" aria-label="Detail pesanan">
            <div class="flex flex-wrap justify-between gap-2">
                <h2 class="font-semibold">{order.summary.supplier_name}</h2>
                <span data-testid="purchase-status" class="text-sm font-medium text-teal-800">{status_label(status)}</span>
            </div>
            <p class="text-sm text-slate-700">{order.summary.note}</p>
            <ul class="divide-y divide-slate-100">
                {order.lines.into_iter().map(|line| view! {
                    <li class="flex flex-wrap justify-between gap-2 py-2 text-sm">
                        <span>{line.name}<br />{format!("{} {} × {}",
                            QuantityMilli(line.ordered.quantity_milli).format_display(), line.unit,
                            MoneyIdr(line.ordered.unit_cost_idr).format_idr())}</span>
                        <strong>{MoneyIdr(line.line_total_idr).format_idr()}</strong>
                    </li>
                }).collect_view()}
            </ul>
            <div class="flex justify-between border-t pt-2"><span>"Total pesanan"</span>
                <strong>{MoneyIdr(order.summary.total_idr).format_idr()}</strong>
            </div>
            {order.summary.document_reference.map(|value| view! {
                <p class="text-sm">"Referensi penerimaan " <strong>{value}</strong></p>
            })}
            {order.summary.due_on.map(|value| view! {
                <p class="text-sm">"Jatuh tempo pembayaran pemasok " <strong>{value}</strong></p>
            })}
            <div class="flex flex-wrap gap-2">
                {(can_approve && status == PurchaseStatus::Draft).then(|| view! {
                    <button type="button" class=PRIMARY disabled=move || workspace.disabled()
                        on:click=move |_| workspace.transition(approve.clone(), "approve", None)>"Setujui pesanan"</button>
                })}
                {(can_edit && (status == PurchaseStatus::Draft || (can_approve && status == PurchaseStatus::Approved))).then(|| view! {
                    <button type="button" class=BUTTON disabled=move || workspace.disabled() on:click=move |_| {
                        if web_sys::window().is_some_and(|window| window.confirm_with_message("Batalkan pesanan pembelian ini?").unwrap_or(false)) {
                            workspace.transition(cancel.clone(), "cancel", None);
                        }
                    }>"Batalkan pesanan"</button>
                })}
            </div>
            {(can_edit && status == PurchaseStatus::Approved).then(|| view! {
                <form class="grid gap-2" on:submit=move |event| {
                    event.prevent_default();
                    workspace.transition(receive.clone(), "receive", Some((reference.get_untracked(), Some(due.get_untracked()).filter(|day| !day.is_empty()))));
                }>
                    <label class="grid gap-1 text-sm">"Referensi surat jalan atau faktur"
                        <input class=FIELD maxlength="120" required on:input=move |event| reference.set(event_target_value(&event)) />
                    </label>
                    <label class="grid gap-1 text-sm">"Jatuh tempo pembayaran pemasok"
                        <input type="date" class=FIELD on:input=move |event| due.set(event_target_value(&event)) />
                    </label>
                    <button type="submit" class=PRIMARY disabled=move || workspace.disabled()>"Terima semua barang"</button>
                </form>
            })}
        </section>
    }
}
