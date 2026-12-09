use karsa_domain::{parse_stocktake_quantity, validate_purchase_lines, MAX_PURCHASE_LINES};
use karsa_shared_types::{
    new_uuid_v7, CreatePurchase, MoneyIdr, PurchaseLineInput, PurchaseOrder, PurchasePage,
    PurchaseStatus, QuantityMilli, ReceivePurchase, SupplierPage, SyncOperatingMode,
    UpdatePurchaseStatus,
};
use leptos::prelude::*;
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
    selected: RwSignal<Option<PurchaseOrder>>,
    busy: RwSignal<bool>,
    pending: RwSignal<Option<(String, String)>>,
}

impl Workspace {
    fn refresh(self, cursor: Option<String>) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match api::purchase_orders(&auth.token, cursor.as_deref()).await {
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

    fn transition(self, order: PurchaseOrder, action: &'static str, reference: Option<String>) {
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
                Some(document_reference) => {
                    api::purchase_command(
                        &auth.token,
                        &id,
                        action,
                        &ReceivePurchase {
                            expected,
                            document_reference,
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
        selected: RwSignal::new(None),
        busy: RwSignal::new(false),
        pending: RwSignal::new(None),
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
                <section aria-label="Riwayat pesanan" class="rounded-xl border border-slate-200 bg-white p-4">
                    {move || workspace.orders.get().map(|page| view! {
                        <p class:hidden=!page.orders.is_empty() class="text-sm text-slate-600">"Belum ada pesanan pembelian."</p>
                        <ul class="divide-y divide-slate-100">
                            {page.orders.into_iter().map(|item| view! {
                                <li>
                                    <button type="button" class="flex w-full flex-wrap justify-between gap-1 py-3 text-left text-sm"
                                        disabled=move || workspace.busy.get()
                                        on:click=move |_| workspace.select(item.id.clone())>
                                        <span><strong>{item.supplier_name}</strong><br />{item.note}</span>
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
                    None if can_edit => view! { <PurchaseDraft workspace=workspace /> }.into_any(),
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
}

impl DraftLine {
    fn new() -> Self {
        Self {
            key: new_uuid_v7(),
            product_id: RwSignal::new(String::new()),
            quantity: RwSignal::new("1".into()),
            cost: RwSignal::new(String::new()),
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
fn PurchaseDraft(workspace: Workspace) -> impl IntoView {
    let supplier_id = RwSignal::new(String::new());
    let supplier_query = RwSignal::new(String::new());
    let supplier_results = RwSignal::new(None::<SupplierPage>);
    let draft_note = RwSignal::new(String::new());
    let rows = RwSignal::new(vec![DraftLine::new()]);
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
                let Some(lines) = rows.with(|lines| lines.iter().map(DraftLine::input).collect::<Option<Vec<_>>>()) else {
                    workspace.app.notify("Periksa kuantitas dan biaya per unit.", true);
                    return;
                };
                if let Err(error) = validate_purchase_lines(&lines) {
                    workspace.app.notify(error.to_string(), true);
                    return;
                }
                workspace.create(supplier_id.get_untracked(), draft_note.get_untracked(), lines);
            }>
            <h2 class="font-semibold">"Pesanan baru"</h2>
            <fieldset disabled=move || workspace.disabled() class="space-y-3">
                <div class="flex flex-wrap items-end gap-2">
                    <label class="grid flex-1 gap-1 text-sm">"Cari pemasok aktif"
                        <input type="search" class=FIELD maxlength="100" on:input=move |event| supplier_query.set(event_target_value(&event)) />
                    </label>
                    <button type="button" class=BUTTON on:click=move |_| search()>"Cari"</button>
                </div>
                <label for="purchase-supplier" class="grid gap-1 text-sm">"Pemasok"
                    <select id="purchase-supplier" data-testid="purchase-supplier" class=FIELD required prop:value=move || supplier_id.get()
                        on:change=move |event| supplier_id.set(event_target_value(&event))>
                        <option value="">"Pilih pemasok"</option>
                        {move || supplier_results.get().into_iter().flat_map(|page| page.suppliers).map(|item| view! {
                            <option value=item.id>{format!("{} · {}", item.code, item.contact.name)}</option>
                        }).collect_view()}
                    </select>
                </label>
                {move || supplier_results.get().filter(|page| page.next_after_code.is_some()).map(|_| view! {
                    <p class="text-sm text-slate-600">"Gunakan nama atau kode untuk mempersempit hasil pemasok."</p>
                })}
                <label class="grid gap-1 text-sm">"Catatan pesanan"
                    <input class=FIELD required maxlength="300" on:input=move |event| draft_note.set(event_target_value(&event)) />
                </label>
                <For each=move || rows.get() key=|line| line.key.clone() let:line>
                    <DraftProduct line=line rows=rows app=workspace.app />
                </For>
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
    view! {
        <fieldset class="grid grid-cols-2 gap-2 rounded-lg bg-slate-50 p-3" aria-label="Baris pembelian">
            <label for=labelled_product_field class="col-span-2 grid gap-1 text-sm">"Produk"
                <select id=product_field data-testid="purchase-product" class=FIELD required prop:value=move || line.product_id.get()
                    on:change=move |event| {
                        let id = event_target_value(&event);
                        line.cost.set(app.products.with_untracked(|products| {
                            products.iter().find(|product| product.id == id)
                                .map(|product| product.cost_idr.to_string()).unwrap_or_default()
                        }));
                        line.product_id.set(id);
                    }>
                    <option value="">"Pilih produk"</option>
                    {move || app.products.get().into_iter().filter(|product| product.active).map(|product| view! {
                        <option value=product.id>{format!("{} · {}", product.sku, product.name)}</option>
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
                    workspace.transition(receive.clone(), "receive", Some(reference.get_untracked()));
                }>
                    <label class="grid gap-1 text-sm">"Referensi surat jalan atau faktur"
                        <input class=FIELD maxlength="120" required on:input=move |event| reference.set(event_target_value(&event)) />
                    </label>
                    <button type="submit" class=PRIMARY disabled=move || workspace.disabled()>"Terima semua barang"</button>
                </form>
            })}
        </section>
    }
}
