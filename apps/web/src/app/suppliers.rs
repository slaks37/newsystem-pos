use leptos::prelude::*;
use newsystem_pos_shared_types::{
    new_uuid_v7, CreateSupplier, Supplier, SupplierContact, SupplierPage, UpdateSupplier,
};
use wasm_bindgen_futures::spawn_local;

use crate::api;

use super::{browser_is_online, AppState};

#[derive(Clone, Copy)]
struct SupplierWorkspace {
    app: AppState,
    list: RwSignal<Option<SupplierPage>>,
    selected: RwSignal<Option<Supplier>>,
    search: RwSignal<String>,
    filter: RwSignal<&'static str>,
}

impl SupplierWorkspace {
    fn refresh(self, after: Option<String>) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        let search = self.search.get_untracked();
        let filter = self.filter.get_untracked();
        spawn_local(async move {
            match api::list_suppliers(&auth.token, &search, filter, after.as_deref()).await {
                Ok(mut page) => self.list.update(|current| {
                    if after.is_some() {
                        if let Some(mut previous) = current.take() {
                            previous.suppliers.append(&mut page.suppliers);
                            page.suppliers = previous.suppliers;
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
        spawn_local(async move {
            match api::get_supplier(&auth.token, &id).await {
                Ok(supplier) => self.selected.set(Some(supplier)),
                Err(error) => self.app.notify(error.display_message(), true),
            }
        });
    }
}

#[component]
pub(super) fn SuppliersView() -> impl IntoView {
    let app = expect_context::<AppState>();
    let workspace = SupplierWorkspace {
        app,
        list: RwSignal::new(None),
        selected: RwSignal::new(None),
        search: RwSignal::new(String::new()),
        filter: RwSignal::new("all"),
    };
    Effect::new(move |_| workspace.refresh(None));
    view! {
        <section class="space-y-4" aria-labelledby="suppliers-title">
            <header class="flex flex-wrap items-center justify-between gap-2">
                <h1 id="suppliers-title" class="text-xl font-bold">"Pemasok"</h1>
                <button type="button" class="rounded-lg border px-3 py-2 text-sm font-medium"
                    on:click=move |_| workspace.selected.set(None)>"Tambah pemasok"</button>
            </header>
            <div class="grid gap-4 lg:grid-cols-2">
                <section class="rounded-xl border border-slate-200 bg-white p-4" aria-label="Daftar pemasok">
                    <form class="grid gap-2 sm:grid-cols-[minmax(0,1fr)_auto_auto]" on:submit=move |event| {
                        event.prevent_default();
                        workspace.refresh(None);
                    }>
                        <label class="sr-only" for="supplier-search">"Cari pemasok"</label>
                        <input id="supplier-search" type="search" maxlength="100" placeholder="Cari nama atau kode"
                            class="rounded-lg border border-slate-300 p-2 text-sm" on:input=move |event| workspace.search.set(event_target_value(&event)) />
                        <label class="sr-only" for="supplier-filter">"Status pemasok"</label>
                        <select id="supplier-filter" class="rounded-lg border border-slate-300 p-2 text-sm"
                            on:change=move |event| {
                                workspace.filter.set(match event_target_value(&event).as_str() {
                                    "active" => "active", "archived" => "archived", _ => "all",
                                });
                                workspace.refresh(None);
                            }>
                            <option value="all">"Semua status"</option><option value="active">"Aktif"</option><option value="archived">"Diarsipkan"</option>
                        </select>
                        <button type="submit" class="rounded-lg border px-3 py-2 text-sm font-medium">"Cari"</button>
                    </form>
                    {move || workspace.list.get().map(|page| view! {
                        <p class:hidden=!page.suppliers.is_empty() class="mt-3 text-sm text-slate-600">"Pemasok tidak ditemukan."</p>
                        <ul class="mt-2 divide-y divide-slate-100">
                            {page.suppliers.into_iter().map(|item| view! {
                                <li>
                                    <button type="button" class="flex w-full items-center justify-between gap-2 py-3 text-left text-sm hover:text-teal-800"
                                        on:click=move |_| workspace.select(item.id.clone())>
                                        <span><strong>{item.contact.name}</strong><br /><span class="text-slate-600">{item.code}</span></span>
                                        <span>{if item.active { "Aktif" } else { "Diarsipkan" }}</span>
                                    </button>
                                </li>
                            }).collect_view()}
                        </ul>
                        {page.next_after_code.map(|position| view! { <button type="button" class="mt-2 text-sm font-medium text-teal-800"
                            on:click=move |_| workspace.refresh(Some(position.clone()))>"Muat pemasok berikutnya"</button> })}
                    })}
                </section>
                {move || view! { <SupplierEditor selected=workspace.selected.get() workspace=workspace /> }}
            </div>
        </section>
    }
}

fn optional(value: String) -> Option<String> {
    (!value.trim().is_empty()).then_some(value)
}

#[component]
fn SupplierInput(
    id: &'static str,
    label: &'static str,
    #[prop(default = "text")] input_type: &'static str,
    value: RwSignal<String>,
    max: u16,
    #[prop(default = false)] required: bool,
    #[prop(default = false)] readonly: bool,
) -> impl IntoView {
    view! {
        <label for=id class="grid gap-1 text-sm">
            <span>{label}</span>
            <input id=id type=input_type class="rounded-lg border border-slate-300 bg-white p-2 read-only:bg-slate-100"
                maxlength=max required=required readonly=readonly prop:value=move || value.get()
                on:input=move |event| value.set(event_target_value(&event)) />
        </label>
    }
}

#[component]
fn SupplierEditor(selected: Option<Supplier>, workspace: SupplierWorkspace) -> impl IntoView {
    let editing = selected.is_some();
    let code = RwSignal::new(
        selected
            .as_ref()
            .map(|value| value.code.clone())
            .unwrap_or_default(),
    );
    let contact = selected.as_ref().map(|supplier| &supplier.contact);
    let name = RwSignal::new(contact.map(|value| value.name.clone()).unwrap_or_default());
    let contact_name = RwSignal::new(
        contact
            .and_then(|value| value.contact_name.clone())
            .unwrap_or_default(),
    );
    let email = RwSignal::new(
        contact
            .and_then(|value| value.email.clone())
            .unwrap_or_default(),
    );
    let phone = RwSignal::new(
        contact
            .and_then(|value| value.phone.clone())
            .unwrap_or_default(),
    );
    let note = RwSignal::new(
        contact
            .and_then(|value| value.note.clone())
            .unwrap_or_default(),
    );
    let busy = RwSignal::new(false);
    let pending = RwSignal::new(None::<(String, String)>);
    let disabled = move || {
        busy.get()
            || matches!(
                workspace.app.sync_mode.get(),
                newsystem_pos_shared_types::SyncOperatingMode::Offline
            )
    };
    let was_active = selected.as_ref().is_some_and(|supplier| supplier.active);
    let saved_contact = selected.as_ref().map(|supplier| supplier.contact.clone());
    let save = move |active: bool, contact: SupplierContact| {
        if busy.get_untracked() || !browser_is_online() {
            return;
        }
        let Some(auth) = workspace.app.auth.get_untracked() else {
            return;
        };
        let code = code.get_untracked();
        let current = selected.clone();
        let fingerprint = serde_json::json!([active, &code, &contact]).to_string();
        let key = match pending.get_untracked() {
            Some((stored, key)) if stored == fingerprint => key,
            _ => new_uuid_v7(),
        };
        pending.set(Some((fingerprint, key.clone())));
        busy.set(true);
        spawn_local(async move {
            let result = if let Some(current) = current {
                api::update_supplier(
                    &auth.token,
                    &current.id,
                    &UpdateSupplier {
                        idempotency_key: key,
                        revision: current.revision,
                        active,
                        contact,
                    },
                )
                .await
            } else {
                api::create_supplier(
                    &auth.token,
                    &CreateSupplier {
                        idempotency_key: key,
                        code,
                        contact,
                    },
                )
                .await
            };
            busy.set(false);
            match result {
                Ok(updated) => {
                    pending.set(None);
                    workspace.selected.set(Some(updated));
                    workspace.refresh(None);
                    workspace.app.notify("Data pemasok disimpan.", false);
                }
                Err(error) => workspace.app.notify(error.display_message(), true),
            }
        });
    };
    let on_save = save.clone();
    view! {
        <form class="space-y-4 rounded-xl border border-slate-200 bg-white p-4" on:submit=move |event| {
            event.prevent_default();
            on_save(if editing { was_active } else { true }, SupplierContact {
                name: name.get_untracked(), contact_name: optional(contact_name.get_untracked()),
                email: optional(email.get_untracked()), phone: optional(phone.get_untracked()), note: optional(note.get_untracked()),
            });
        }>
            <h2 class="font-semibold">{if editing { "Detail pemasok" } else { "Pemasok baru" }}</h2>
            <div class="grid gap-3 sm:grid-cols-2">
                <SupplierInput id="supplier-code" label="Kode pemasok" value=code max=32 required=true readonly=editing />
                <SupplierInput id="supplier-name" label="Nama pemasok" value=name max=120 required=true />
                <SupplierInput id="supplier-contact" label="Nama kontak" value=contact_name max=120 />
                <SupplierInput id="supplier-email" label="Email kontak" input_type="email" value=email max=254 />
                <SupplierInput id="supplier-phone" label="Telepon kontak" input_type="tel" value=phone max=40 />
            </div>
            <label for="supplier-note" class="grid gap-1 text-sm">
                <span>"Catatan pemasok"</span>
                <textarea id="supplier-note" rows="3" maxlength="600" class="rounded-lg border border-slate-300 p-2"
                    prop:value=move || note.get() on:input=move |event| note.set(event_target_value(&event)) />
            </label>
            <div class="flex flex-wrap gap-2">
                <button type="submit" data-testid="supplier-save" disabled=disabled
                    class="rounded-lg bg-teal-700 px-4 py-2 text-sm font-semibold text-white disabled:opacity-50">"Simpan pemasok"</button>
                {saved_contact.map(|contact| view! {
                    <button type="button" data-testid="supplier-toggle" disabled=disabled
                        class="rounded-lg border px-4 py-2 text-sm font-medium disabled:opacity-50"
                        on:click=move |_| save(!was_active, contact.clone())>
                        {if was_active { "Arsipkan pemasok" } else { "Aktifkan kembali" }}
                    </button>
                })}
            </div>
        </form>
    }
}
