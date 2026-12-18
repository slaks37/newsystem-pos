mod history;
use std::future::Future;

use leptos::prelude::*;
use newsystem_pos_shared_types::{
    new_uuid_v7, CreateReceivable, Customer, CustomerContact, CustomerMembership, CustomerPage,
    CustomerReceivable, LookupMembership, MoneyIdr, ReceivablePage, Role, SaveCustomer,
};
use wasm_bindgen_futures::spawn_local;

use super::{browser_is_online, score::GrowthScorePanel, AppState};
use crate::api::{self, ApiError};

const CUSTOMERS: &str = "/api/v1/crm/customers";
const RECEIVABLES: &str = "/api/v1/crm/receivables";
const FIELD: &str = "min-w-0 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm";
const BUTTON: &str =
    "rounded-lg border border-slate-300 px-3 py-2 text-sm font-semibold disabled:opacity-50";
const PRIMARY: &str =
    "rounded-lg bg-teal-800 px-3 py-2 text-sm font-semibold text-white disabled:opacity-50";

#[derive(Clone, Copy)]
struct Workspace {
    app: AppState,
    busy: RwSignal<bool>,
    search: RwSignal<String>,
    customers: RwSignal<Option<CustomerPage>>,
    selected: RwSignal<Option<Customer>>,
    receivables: RwSignal<Option<ReceivablePage>>,
    paid_only: RwSignal<bool>,
    current_customer_only: RwSignal<bool>,
    pending: RwSignal<Option<(String, String)>>,
}

impl Workspace {
    fn run<F, Work>(self, work: F)
    where
        F: FnOnce(String) -> Work + 'static,
        Work: Future<Output = Result<(), ApiError>> + 'static,
    {
        if self.busy.get_untracked() {
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        if !browser_is_online() {
            self.app.notify("Data pelanggan memerlukan koneksi.", true);
            return;
        }
        self.busy.set(true);
        spawn_local(async move {
            let result = work(auth.token).await;
            if self.busy.try_set(false).is_none() {
                if let Err(error) = result {
                    self.app.notify(error.display_message(), true);
                }
            }
        });
    }

    fn request_key(self, fingerprint: String) -> String {
        match self.pending.get_untracked() {
            Some((previous, key)) if previous == fingerprint => key,
            _ => {
                let key = new_uuid_v7();
                self.pending.set(Some((fingerprint, key.clone())));
                key
            }
        }
    }

    async fn load_customers(self, token: &str, after: Option<String>) -> Result<(), ApiError> {
        let Some(query) = self.search.try_get_untracked() else {
            return Ok(());
        };
        let mut path = format!("{CUSTOMERS}?q={}", js_sys::encode_uri_component(&query));
        if let Some(cursor) = &after {
            path.push_str(&format!("&after={}", js_sys::encode_uri_component(cursor)));
        }
        let mut page: CustomerPage =
            api::send_json::<(), _>("GET", &path, Some(token), None).await?;
        if let Some(Some(mut old)) = self
            .customers
            .try_get_untracked()
            .filter(|_| after.is_some())
        {
            old.customers.append(&mut page.customers);
            page.customers = old.customers;
        }
        let _ = self.customers.try_set(Some(page));
        Ok(())
    }

    async fn load_receivables(self, token: &str, after: Option<String>) -> Result<(), ApiError> {
        let Some(paid_only) = self.paid_only.try_get_untracked() else {
            return Ok(());
        };
        let status = if paid_only { "paid" } else { "open" };
        let mut path = format!("{RECEIVABLES}?status={status}");
        if let Some(customer) = self
            .selected
            .get_untracked()
            .filter(|_| self.current_customer_only.get_untracked())
        {
            path.push_str(&format!("&customer_id={}", customer.id));
        }
        if let Some(cursor) = &after {
            path.push_str(&format!("&after={}", js_sys::encode_uri_component(cursor)));
        }
        let mut page: ReceivablePage =
            api::send_json::<(), _>("GET", &path, Some(token), None).await?;
        if let Some(Some(mut old)) = self
            .receivables
            .try_get_untracked()
            .filter(|_| after.is_some())
        {
            old.receivables.append(&mut page.receivables);
            page.receivables = old.receivables;
        }
        let _ = self.receivables.try_set(Some(page));
        Ok(())
    }

    fn select(self, customer: Option<Customer>) {
        self.run(move |token| async move {
            self.current_customer_only.set(customer.is_some());
            self.selected.set(customer);
            self.receivables.set(None);
            self.load_receivables(&token, None).await
        });
    }
}

#[component]
pub(super) fn CustomersView() -> impl IntoView {
    let refresh = RwSignal::new(0u32);
    let workspace = Workspace {
        app: expect_context(),
        busy: RwSignal::new(false),
        search: RwSignal::new(String::new()),
        customers: RwSignal::new(None),
        selected: RwSignal::new(None),
        receivables: RwSignal::new(None),
        paid_only: RwSignal::new(false),
        current_customer_only: RwSignal::new(false),
        pending: RwSignal::new(None),
    };
    Effect::new(move |_| {
        workspace.run(move |token| async move {
            workspace.load_customers(&token, None).await?;
            workspace.load_receivables(&token, None).await
        })
    });
    view! {
        <section class="space-y-4" aria-labelledby="customers-title">
            <h1 id="customers-title" class="text-xl font-bold">"Pelanggan & Keanggotaan"</h1>
            <Show when=move || workspace.app.auth.with(|auth| auth.as_ref().is_some_and(|auth| auth.role == Role::Owner))>
                <details><summary class="cursor-pointer text-sm">"Analisis pelanggan kembali"</summary>
                <super::growth::business::CustomerRetentionPanel />
                <GrowthScorePanel customer_only=true /></details>
            </Show>
            <history::FollowUps workspace=workspace refresh=refresh />
            <div class="grid items-start gap-4 lg:grid-cols-2">
                <section class="min-w-0 space-y-3 rounded-xl border border-slate-200 bg-white p-4" aria-label="Daftar pelanggan">
                    <form class="flex flex-wrap items-end gap-2" on:submit=move |event| {
                        event.prevent_default();
                        workspace.run(move |token| async move { workspace.load_customers(&token, None).await });
                    }>
                        <label class="grid min-w-36 flex-1 gap-1 text-sm">"Cari pelanggan atau kode anggota"
                            <input type="search" class=FIELD maxlength="100" disabled=move || workspace.busy.get()
                                prop:value=move || workspace.search.get()
                                on:input=move |event| workspace.search.set(event_target_value(&event)) />
                        </label>
                        <button class=BUTTON disabled=move || workspace.busy.get()>"Cari"</button>
                    </form>
                    {move ||workspace.selected.get().map(|customer|view!{<history::Profile workspace=workspace customer=customer refresh=refresh />})}
                    <button type="button" class=BUTTON disabled=move || workspace.busy.get()
                        on:click=move |_| workspace.select(None)>"Pelanggan baru"</button>
                    {move || workspace.customers.get().map(|data| view! {
                        <p class:hidden=!data.customers.is_empty() class="text-sm text-slate-600">"Belum ada pelanggan yang cocok."</p>
                        <ul class="divide-y divide-slate-100">
                            {data.customers.into_iter().map(|customer| {
                                let display = customer.contact.clone();
                                view! {
                                    <li>
                                        <button type="button" class="flex w-full flex-wrap justify-between gap-1 py-2 text-left text-sm" disabled=move || workspace.busy.get()
                                            on:click=move |_| workspace.select(Some(customer.clone()))>
                                            <strong class="break-all">{display.name}</strong>
                                            <span class="text-teal-900">{display.member_code.map(|code| format!("Anggota {code}"))}</span>
                                        </button>
                                    </li>
                                }
                            }).collect_view()}
                        </ul>
                        {data.next_after.map(|cursor| view! {
                            <button type="button" class=BUTTON disabled=move || workspace.busy.get() on:click=move |_| {
                                let cursor = cursor.clone();
                                workspace.run(move |token| async move { workspace.load_customers(&token, Some(cursor)).await });
                            }>"Muat pelanggan berikutnya"</button>
                        })}
                    })}
                    {move || view! { <CustomerForm workspace=workspace record=workspace.selected.get() /> }}
                </section>
                <section class="min-w-0 space-y-3 rounded-xl border border-slate-200 bg-white p-4" aria-labelledby="outstanding-title">
                    <h2 id="outstanding-title" class="font-semibold">"Tagihan pelanggan"</h2>
                    <p class="text-sm text-slate-600">"Buku tagihan manual. Pelunasan di sini memperbarui status tagihan. Kas dan jurnal memiliki pencatatan tersendiri."</p>
                    <label class="flex items-center gap-2 text-sm">
                        <input type="checkbox" prop:checked=move || workspace.paid_only.get() disabled=move || workspace.busy.get()
                            on:change=move |event| {
                                let paid = event_target_checked(&event);
                                workspace.run(move |token| async move {
                                    workspace.paid_only.set(paid);
                                    workspace.receivables.set(None);
                                    workspace.load_receivables(&token, None).await
                                });
                            } />"Lihat tagihan lunas"
                    </label>
                    <Show when=move || workspace.selected.with(Option::is_some)>
                        <label class="flex items-center gap-2 text-sm">
                            <input type="checkbox" prop:checked=move || workspace.current_customer_only.get() disabled=move || workspace.busy.get()
                                on:change=move |event| {
                                    let selected_only = event_target_checked(&event);
                                    workspace.run(move |token| async move {
                                        workspace.current_customer_only.set(selected_only);
                                        workspace.receivables.set(None);
                                        workspace.load_receivables(&token, None).await
                                    });
                                } />"Tagihan pelanggan terpilih"
                        </label>
                    </Show>
                    {move || workspace.receivables.get().map(|data| view! {
                        <p class:hidden=!data.receivables.is_empty() class="text-sm text-slate-600">"Belum ada tagihan dalam daftar ini."</p>
                        <ul class="divide-y divide-slate-100">
                            {data.receivables.into_iter().map(|record| view! { <ReceivableRow workspace=workspace record=record /> }).collect_view()}
                        </ul>
                        {data.next_after.map(|cursor| view! {
                            <button type="button" class=BUTTON disabled=move || workspace.busy.get() on:click=move |_| {
                                let cursor = cursor.clone();
                                workspace.run(move |token| async move { workspace.load_receivables(&token, Some(cursor)).await });
                            }>"Muat tagihan berikutnya"</button>
                        })}
                    })}
                    {move || workspace.selected.get().map(|customer| view! {
                        <ReceivableForm workspace=workspace customer_id=customer.id />
                    })}
                </section>
            </div>
        </section>
    }
}

#[component]
fn CustomerForm(workspace: Workspace, record: Option<Customer>) -> impl IntoView {
    let contact = record.as_ref().map(|record| record.contact.clone());
    let name = RwSignal::new(
        contact
            .as_ref()
            .map(|value| value.name.clone())
            .unwrap_or_default(),
    );
    let phone = RwSignal::new(
        contact
            .as_ref()
            .and_then(|value| value.phone.clone())
            .unwrap_or_default(),
    );
    let member_code = RwSignal::new(
        contact
            .as_ref()
            .and_then(|value| value.member_code.clone())
            .unwrap_or_default(),
    );
    let note = RwSignal::new(contact.and_then(|value| value.note).unwrap_or_default());
    let heading = if record.is_some() {
        "Ubah pelanggan"
    } else {
        "Tambah pelanggan"
    };
    view! {
        <form class="space-y-2 border-t border-slate-200 pt-3" on:submit=move |event| {
            event.prevent_default();
            let record = record.clone();
            workspace.run(move |token| async move {
                let contact = CustomerContact { name: name.get_untracked(), phone: Some(phone.get_untracked()),
                    member_code: Some(member_code.get_untracked()), note: Some(note.get_untracked()) };
                let path = record.as_ref().map(|record| format!("{CUSTOMERS}/{}",record.id));
                let revision = record.as_ref().map(|record| record.revision);
                let key = workspace.request_key(serde_json::json!([&path,revision,&contact]).to_string());
                let input = SaveCustomer { idempotency_key: key, revision, contact };
                let result: Customer = api::send_json(if path.is_some() { "PUT" } else { "POST" },
                    path.as_deref().unwrap_or(CUSTOMERS), Some(&token), Some(&input)).await?;
                if workspace.selected.try_set(Some(result)).is_some() { return Ok(()); }
                workspace.current_customer_only.set(true);
                workspace.pending.set(None);
                workspace.app.notify("Pelanggan tersimpan.", false);
                workspace.load_customers(&token, None).await?;
                workspace.load_receivables(&token, None).await
            });
        }>
            <h2 class="font-semibold">{heading}</h2>
            <fieldset class="grid gap-2" disabled=move || workspace.busy.get()>
                <label class="grid gap-1 text-sm">"Nama pelanggan"
                    <input class=FIELD required maxlength="150" prop:value=move || name.get()
                        on:input=move |event| name.set(event_target_value(&event)) />
                </label>
                <label class="grid gap-1 text-sm">"Telepon"
                    <input type="tel" class=FIELD maxlength="40" prop:value=move || phone.get()
                        on:input=move |event| phone.set(event_target_value(&event)) />
                </label>
                <label class="grid gap-1 text-sm">"Kode anggota"
                    <input class=FIELD maxlength="48" pattern="[A-Za-z0-9_\\-]+" prop:value=move || member_code.get()
                        on:input=move |event| member_code.set(event_target_value(&event)) />
                    <span class="text-xs text-slate-600">"Isi kode unik untuk mengaktifkan keanggotaan."</span>
                </label>
                <label class="grid gap-1 text-sm">"Catatan pelanggan"
                    <input class=FIELD maxlength="500" prop:value=move || note.get()
                        on:input=move |event| note.set(event_target_value(&event)) />
                </label>
                <button class=PRIMARY>"Simpan pelanggan"</button>
            </fieldset>
        </form>
    }
}

#[component]
fn ReceivableForm(workspace: Workspace, customer_id: String) -> impl IntoView {
    let reference = RwSignal::new(String::new());
    let amount = RwSignal::new(String::new());
    let due = RwSignal::new(String::new());
    view! {
        <form class="space-y-2 border-t border-slate-200 pt-3" on:submit=move |event| {
            event.prevent_default();
            let customer_id = customer_id.clone();
            let Ok(amount_idr) = amount.get_untracked().parse() else { return };
            workspace.run(move |token| async move {
                let due_on = due.get_untracked();
                let document = reference.get_untracked();
                let key = workspace.request_key(serde_json::json!([&customer_id,&document,amount_idr,&due_on]).to_string());
                let input = CreateReceivable { idempotency_key: key, customer_id, reference: document, amount_idr, due_on };
                let _: CustomerReceivable = api::send_json("POST", RECEIVABLES, Some(&token), Some(&input)).await?;
                if workspace.pending.try_set(None).is_some() { return Ok(()); }
                reference.set(String::new());
                amount.set(String::new());
                due.set(String::new());
                workspace.paid_only.set(false);
                workspace.current_customer_only.set(true);
                workspace.app.notify("Tagihan tersimpan.", false);
                workspace.load_receivables(&token, None).await
            });
        }>
            <h3 class="font-semibold">"Catat tagihan pelanggan terpilih"</h3>
            <fieldset class="grid gap-2" disabled=move || workspace.busy.get()>
                <label class="grid gap-1 text-sm">"Referensi tagihan"
                    <input class=FIELD required maxlength="120" prop:value=move || reference.get()
                        on:input=move |event| reference.set(event_target_value(&event)) />
                </label>
                <label class="grid gap-1 text-sm">"Nominal tagihan (Rp)"
                    <input type="number" class=FIELD min="1" max="1000000000000" step="1" required prop:value=move || amount.get()
                        on:input=move |event| amount.set(event_target_value(&event)) />
                </label>
                <label class="grid gap-1 text-sm">"Jatuh tempo pelanggan"
                    <input type="date" class=FIELD required prop:value=move || due.get()
                        on:input=move |event| due.set(event_target_value(&event)) />
                </label>
                <button class=PRIMARY>"Simpan tagihan"</button>
            </fieldset>
        </form>
    }
}

#[component]
fn ReceivableRow(workspace: Workspace, record: CustomerReceivable) -> impl IntoView {
    let pending = record.paid_at.is_none();
    let details = format!(
        "Jatuh tempo {} · {}",
        record.due_on,
        MoneyIdr(record.amount_idr).format_idr()
    );
    view! {
        <li class="flex flex-wrap items-start justify-between gap-2 py-2 text-sm">
            <div class="min-w-0">
                <strong class="break-all">{record.customer_name}</strong>
                <p class="break-all">{record.reference}</p>
                <p>{details}</p>
                {(!pending).then(|| view! { <span class="font-medium text-teal-800">"Lunas"</span> })}
            </div>
            {pending.then(|| view! {
                <button type="button" class=BUTTON disabled=move || workspace.busy.get()
                    on:click=move |_| {
                        if !web_sys::window().is_some_and(|window| window.confirm_with_message("Tandai tagihan sudah dibayar penuh?").unwrap_or(false)) {
                            return;
                        }
                        let path = format!("{RECEIVABLES}/{}/paid", record.id);
                        workspace.run(move |token| async move {
                            let _: CustomerReceivable = api::send_json::<(), _>("POST", &path, Some(&token), None).await?;
                            workspace.load_receivables(&token, None).await
                        });
                    }>"Tandai lunas"</button>
            })}
        </li>
    }
}

#[component]
pub(super) fn CashierMembership(
    selected: RwSignal<Option<CustomerMembership>>,
    code: RwSignal<String>,
    searching: RwSignal<bool>,
    status: RwSignal<String>,
    checkout_busy: RwSignal<bool>,
) -> impl IntoView {
    let app = expect_context::<AppState>();
    view! {
        <details class="space-y-2 rounded-lg border border-slate-200 p-3">
            <summary class="cursor-pointer text-sm font-semibold">
                {move || selected.get().map(|member|format!("Anggota {}",member.member_code))
                    .unwrap_or_else(||"Hubungkan anggota".into())}
            </summary>
            <label class="grid gap-1 text-sm">"Kode anggota"
                <input class=FIELD maxlength="48" prop:value=move || code.get()
                    disabled=move || checkout_busy.get() || searching.get()
                    on:input=move |event| {
                        code.set(event_target_value(&event));
                        selected.set(None);
                        status.set(String::new());
                    } />
            </label>
            <div class="flex flex-wrap gap-2">
                <button type="button" class=BUTTON
                    disabled=move || checkout_busy.get() || searching.get() || code.with(|value|value.trim().is_empty())
                    on:click=move |_| {
                        if !browser_is_online() {
                            status.set("Sambungkan perangkat untuk mencari kode anggota.".into());
                            return;
                        }
                        let Some(auth)=app.auth.get_untracked() else { return };
                        let member_code=code.get_untracked();
                        searching.set(true);
                        spawn_local(async move {
                            let result = api::send_json::<_,CustomerMembership>("POST","/api/v1/crm/membership/lookup",
                                Some(&auth.token),Some(&LookupMembership{member_code})).await;
                            let _ = searching.try_set(false);
                            if checkout_busy.try_get_untracked().unwrap_or(true) { return }
                            match result {
                                Ok(member) => { let _=selected.try_set(Some(member)); let _=status.try_set("Anggota terhubung ke transaksi ini.".into()); }
                                Err(error) => { let _=status.try_set(error.display_message()); }
                            }
                        });
                    }>"Cari kode"</button>
                <button type="button" class=BUTTON disabled=move || checkout_busy.get() || searching.get()
                    on:click=move |_| { code.set(String::new()); selected.set(None); status.set(String::new()); }>
                    "Lepas anggota"
                </button>
            </div>
            <p class="text-xs text-slate-700" role="status">{move || status.get()}</p>
        </details>
    }
}
