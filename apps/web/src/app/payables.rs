use leptos::prelude::*;
use newsystem_pos_shared_types::{
    format_wib_timestamp, new_uuid_v7, MoneyIdr, RecordSupplierPayment, ReverseSupplierPayment,
    SupplierPayableDetail, SupplierPayablePage, SupplierPayment, SyncOperatingMode,
};
use wasm_bindgen_futures::spawn_local;

use crate::api;

use super::{browser_is_online, refresh_cloud_views, AppState};

const FIELD: &str = "min-w-0 rounded-lg border border-slate-300 px-3 py-2 text-sm";
const PRIMARY: &str =
    "rounded-lg bg-teal-800 px-3 py-2 text-sm font-semibold text-white disabled:opacity-50";
const SECONDARY: &str =
    "rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium disabled:opacity-50";

#[derive(Clone, Copy)]
struct Workspace {
    app: AppState,
    page: RwSignal<Option<SupplierPayablePage>>,
    detail: RwSignal<Option<SupplierPayableDetail>>,
    reversal: RwSignal<Option<SupplierPayment>>,
    busy: RwSignal<bool>,
    pending: RwSignal<Option<(String, String)>>,
}

impl Workspace {
    fn load(self, cursor: Option<String>) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match api::list_supplier_payables(&auth.token, cursor.as_deref()).await {
                Ok(mut page) => self.page.update(|saved| {
                    if cursor.is_some() {
                        if let Some(mut previous) = saved.take() {
                            previous.payables.append(&mut page.payables);
                            page.payables = previous.payables;
                        }
                    }
                    *saved = Some(page);
                }),
                Err(error) => self.app.notify(error.display_message(), true),
            }
        });
    }

    fn show(self, id: String, cursor: Option<String>) {
        if self.busy.get_untracked() {
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        self.busy.set(true);
        self.reversal.set(None);
        spawn_local(async move {
            match api::supplier_payable(&auth.token, &id, cursor.as_deref()).await {
                Ok(mut detail) => self.detail.update(|saved| {
                    if cursor.is_some() {
                        if let Some(mut previous) =
                            saved.take().filter(|old| old.payable.order_id == id)
                        {
                            previous.entries.append(&mut detail.entries);
                            detail.entries = previous.entries;
                        }
                    }
                    *saved = Some(detail);
                }),
                Err(error) => self.app.notify(error.display_message(), true),
            }
            self.busy.set(false);
        });
    }

    fn disabled(self) -> bool {
        self.busy.get() || matches!(self.app.sync_mode.get(), SyncOperatingMode::Offline)
    }

    fn ready(self) -> bool {
        !self.busy.get_untracked() && browser_is_online()
    }

    fn key(self, fingerprint: String) -> String {
        if let Some((prior, id)) = self.pending.get_untracked() {
            if prior == fingerprint {
                return id;
            }
        }
        let id = new_uuid_v7();
        self.pending.set(Some((fingerprint, id.clone())));
        id
    }

    fn save(self, result: Result<SupplierPayableDetail, api::ApiError>) {
        match result {
            Ok(detail) => {
                self.reversal.set(None);
                self.pending.set(None);
                self.detail.set(Some(detail));
                self.load(None);
                if let Some(auth) = self.app.auth.get_untracked() {
                    refresh_cloud_views(self.app, auth);
                }
            }
            Err(error) => self.app.notify(error.display_message(), true),
        }
        self.busy.set(false);
    }
}

#[component]
pub(super) fn SupplierPayablesView(can_write: bool) -> impl IntoView {
    let workspace = Workspace {
        app: expect_context::<AppState>(),
        page: RwSignal::new(None),
        detail: RwSignal::new(None),
        reversal: RwSignal::new(None),
        busy: RwSignal::new(false),
        pending: RwSignal::new(None),
    };
    Effect::new(move |_| workspace.load(None));
    view! {
        <section class="space-y-4" aria-labelledby="supplier-payables-title">
            <h1 id="supplier-payables-title" class="text-xl font-bold">"Utang pemasok"</h1>
            <div class="grid items-start gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                <section class="rounded-xl border border-slate-200 bg-white p-4" aria-label="Daftar utang pemasok">
                    {move || workspace.page.get().map(|page| view! {
                        <p class:hidden=!page.payables.is_empty() class="text-sm text-slate-600">"Belum ada penerimaan pembelian bernilai utang."</p>
                        <ul class="divide-y divide-slate-100">
                            {page.payables.into_iter().map(|row| view! {
                                <li>
                                    <button type="button" class="flex w-full flex-wrap justify-between gap-1 py-3 text-left text-sm"
                                        disabled=move || workspace.busy.get()
                                        on:click=move |_| workspace.show(row.order_id.clone(),None)>
                                        <span><strong>{row.supplier_name}</strong><br />{row.document_reference}</span>
                                        <strong>{if row.outstanding_idr == 0 { "Lunas".into() } else { MoneyIdr(row.outstanding_idr).format_idr() }}</strong>
                                    </button>
                                </li>
                            }).collect_view()}
                        </ul>
                        {page.next_before.map(|position| view! {
                            <button type="button" class=SECONDARY on:click=move |_| workspace.load(Some(position.clone()))>
                                "Muat penerimaan berikutnya"
                            </button>
                        })}
                    })}
                </section>
                {move || match workspace.detail.get() {
                    Some(detail) => view! { <PayableDetail workspace=workspace detail=detail can_write=can_write /> }.into_any(),
                    None => view! { <p class="text-sm text-slate-600">"Pilih penerimaan untuk melihat pembayaran pemasok."</p> }.into_any(),
                }}
            </div>
        </section>
    }
}

#[component]
fn PayableDetail(
    workspace: Workspace,
    detail: SupplierPayableDetail,
    can_write: bool,
) -> impl IntoView {
    let order_id = detail.payable.order_id;
    let selected_order = StoredValue::new(order_id.clone());
    let due = detail.payable.outstanding_idr;
    view! {
        <section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" aria-label="Detail utang pemasok">
            <h2 class="font-semibold">{detail.payable.supplier_name}</h2>
            <p class="text-sm text-slate-600">{detail.payable.document_reference}</p>
            <dl class="grid grid-cols-2 gap-2 text-sm sm:grid-cols-3">
                <div><dt>"Total pembelian"</dt><dd class="font-semibold">{MoneyIdr(detail.payable.total_idr).format_idr()}</dd></div>
                <div><dt>"Sudah dibayar"</dt><dd class="font-semibold">{MoneyIdr(detail.payable.paid_idr).format_idr()}</dd></div>
                <div><dt>"Sisa utang"</dt><dd class="font-semibold" data-testid="payable-outstanding">{MoneyIdr(due).format_idr()}</dd></div>
            </dl>
            <ul class="divide-y divide-slate-100">
                {detail.entries.into_iter().map(|payment| {
                    let selected = payment.clone();
                    let can_reverse = can_write && payment.reverses_id.is_none() && payment.reversed_at.is_none();
                    view! {
                        <li class="space-y-1 py-2 text-sm">
                            <p><strong>{payment.bank_reference}</strong> " · " {MoneyIdr(payment.amount_idr).format_idr()}</p>
                            <p class="text-slate-600">{format_wib_timestamp(&payment.recorded_at)}</p>
                            {payment.reversed_at.map(|_| view! { <p class="text-amber-900">"Pembayaran dibalik"</p> })}
                            {payment.reversal_reason.map(|reason| view! { <p class="text-amber-900">"Jurnal pembalik · " {reason}</p> })}
                            {can_reverse.then(|| view! {
                                <button type="button" class=SECONDARY disabled=move || workspace.disabled()
                                    on:click=move |_| workspace.reversal.set(Some(selected.clone()))>"Balik pembayaran"</button>
                            })}
                        </li>
                    }
                }).collect_view()}
            </ul>
            {detail.next_before.map(|cursor| view! {
                <button type="button" class=SECONDARY disabled=move || workspace.busy.get()
                    on:click=move |_| workspace.show(order_id.clone(),Some(cursor.clone()))>
                    "Muat pembayaran berikutnya"
                </button>
            })}
            {can_write.then(|| view! {
                {move || match workspace.reversal.get() {
                    Some(payment) => view! { <ReverseSupplierPaymentForm workspace=workspace order=selected_order.get_value() payment=payment /> }.into_any(),
                    None if due > 0 => view! { <BankPaymentForm workspace=workspace order=selected_order.get_value() due=due /> }.into_any(),
                    None => view! { <p class="font-semibold text-teal-800">"Lunas"</p> }.into_any(),
                }}
            })}
        </section>
    }
}

#[component]
fn BankPaymentForm(workspace: Workspace, order: String, due: i64) -> impl IntoView {
    let amount = RwSignal::new(String::new());
    let bank_reference = RwSignal::new(String::new());
    view! {
        <form class="space-y-2 border-t border-slate-100 pt-3" on:submit=move |event| {
            event.prevent_default();
            if !workspace.ready() { return; }
            let Some(auth) = workspace.app.auth.get_untracked() else { return };
            let Ok(amount_idr) = amount.get_untracked().trim().parse::<i64>() else {
                workspace.app.notify("Masukkan nominal rupiah tanpa pemisah.", true);
                return;
            };
            if !(1..=due).contains(&amount_idr) {
                workspace.app.notify("Nominal harus lebih dari nol dan dalam sisa utang.", true);
                return;
            }
            let bank_reference = bank_reference.get_untracked().trim().to_owned();
            let id = order.clone();
            let idempotency_key = workspace.key(serde_json::json!(["payment",&id,amount_idr,&bank_reference]).to_string());
            workspace.busy.set(true);
            spawn_local(async move {
                workspace.save(api::record_supplier_payment(&auth.token,&id,&RecordSupplierPayment {
                    idempotency_key,amount_idr,bank_reference,
                }).await);
            });
        }>
            <fieldset class="grid gap-2 sm:grid-cols-2" disabled=move || workspace.disabled()>
                <label class="grid gap-1 text-sm">"Nominal pembayaran (Rp)"
                    <input class=FIELD required maxlength="16" inputmode="numeric" on:input=move |evt| amount.set(event_target_value(&evt)) />
                </label>
                <label class="grid gap-1 text-sm">"Referensi transfer yang sudah dilakukan"
                    <input class=FIELD required maxlength="100" on:input=move |evt| bank_reference.set(event_target_value(&evt)) />
                </label>
                <button type="submit" class=PRIMARY>"Catat pembayaran bank"</button>
            </fieldset>
        </form>
    }
}

#[component]
fn ReverseSupplierPaymentForm(
    workspace: Workspace,
    order: String,
    payment: SupplierPayment,
) -> impl IntoView {
    let reason = RwSignal::new(String::new());
    let payment_id = payment.id;
    view! {
        <form class="space-y-2 border-t border-slate-100 pt-3" on:submit=move |event| {
            event.prevent_default();
            if !workspace.ready() { return; }
            let Some(auth) = workspace.app.auth.get_untracked() else { return };
            let order = order.clone();
            let payment = payment_id.clone();
            let reason = reason.get_untracked().trim().to_owned();
            let idempotency_key = workspace.key(serde_json::json!(["reverse",&order,&payment,&reason]).to_string());
            workspace.busy.set(true);
            spawn_local(async move {
                workspace.save(api::reverse_supplier_payment(&auth.token,&order,&payment,&ReverseSupplierPayment {
                    idempotency_key,reason,
                }).await);
            });
        }>
            <p class="text-sm">{payment.bank_reference} " · " {MoneyIdr(payment.amount_idr).format_idr()}</p>
            <label class="grid gap-1 text-sm">"Alasan pembalik pembayaran"
                <input class=FIELD required maxlength="200" on:input=move |evt| reason.set(event_target_value(&evt)) />
            </label>
            <button type="submit" class=PRIMARY disabled=move || workspace.disabled()>"Simpan pembalik pembayaran"</button>
            <button type="button" class=SECONDARY disabled=move || workspace.busy.get() on:click=move |_| workspace.reversal.set(None)>"Kembali"</button>
        </form>
    }
}
