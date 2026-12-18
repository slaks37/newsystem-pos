mod incoming;
use std::collections::BTreeMap;

use leptos::prelude::*;
use newsystem_pos_domain::{parse_stocktake_quantity, MAX_STOCKTAKE_PRODUCTS};
use newsystem_pos_shared_types::{
    format_wib_timestamp, new_uuid_v7, FinalizeStocktake, QuantityMilli, SaveStocktake,
    StartStocktake, Stocktake, StocktakeCount, StocktakePage, StocktakeStatus,
};
use wasm_bindgen_futures::spawn_local;

use crate::api;

use super::{browser_is_online, refresh_cloud_views, AppState};

#[derive(Clone, Copy)]
struct StocktakeState {
    app: AppState,
    history: RwSignal<Option<StocktakePage>>,
    selected: RwSignal<Option<Stocktake>>,
    selected_products: RwSignal<Vec<String>>,
    current_counts: RwSignal<BTreeMap<String, String>>,
    busy: RwSignal<bool>,
    pending: RwSignal<Option<(String, String)>>,
}

impl StocktakeState {
    fn refresh(self, cursor: Option<String>) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match api::stocktake_list(&auth.token, cursor.as_deref()).await {
                Ok(mut page) => self.history.update(|current| {
                    if cursor.is_some() {
                        if let Some(mut old) = current.take() {
                            old.stocktakes.append(&mut page.stocktakes);
                            page.stocktakes = old.stocktakes;
                        }
                    }
                    *current = Some(page);
                }),
                Err(error) => self.app.notify(error.display_message(), true),
            }
        });
    }

    fn show(self, id: String) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match api::stocktake_detail(&auth.token, &id).await {
                Ok(result) => self.open_report(result),
                Err(error) => self.app.notify(error.display_message(), true),
            }
        });
    }

    fn open_report(self, report: Stocktake) {
        self.current_counts.set(
            report
                .lines
                .iter()
                .filter_map(|line| {
                    line.counted_milli.map(|value| {
                        (
                            line.product_id.clone(),
                            QuantityMilli(value).format_display(),
                        )
                    })
                })
                .collect(),
        );
        self.selected.set(Some(report));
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

    fn send_start(self, note: String) {
        let product_ids = self.selected_products.get_untracked();
        if self.busy.get_untracked() || !browser_is_online() || product_ids.is_empty() {
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        let idempotency_key =
            self.request_key(serde_json::json!(["start", &note, &product_ids]).to_string());
        self.busy.set(true);
        spawn_local(async move {
            let result = api::start_stocktake(
                &auth.token,
                &StartStocktake {
                    idempotency_key,
                    note,
                    product_ids,
                },
            )
            .await;
            match result {
                Ok(result) => {
                    self.open_report(result);
                    self.selected_products.set(Vec::new());
                    self.pending.set(None);
                    self.refresh(None);
                }
                Err(error) => self.app.notify(error.display_message(), true),
            }
            self.busy.set(false);
        });
    }

    fn send_counts(self, report: &Stocktake) {
        if self.busy.get_untracked() || !browser_is_online() {
            return;
        }
        let current = self.current_counts.get_untracked();
        let mut counts = Vec::new();
        for line in &report.lines {
            let Some(value) = current
                .get(&line.product_id)
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
            else {
                if line.counted_milli.is_some() {
                    self.app.notify(
                        format!(
                            "Isi kembali jumlah fisik {} atau batalkan lembar.",
                            line.sku
                        ),
                        true,
                    );
                    return;
                }
                continue;
            };
            let Some(counted_milli) = parse_stocktake_quantity(value) else {
                self.app
                    .notify(format!("Jumlah fisik {} tidak valid.", line.sku), true);
                return;
            };
            counts.push(StocktakeCount {
                product_id: line.product_id.clone(),
                counted_milli,
            });
        }
        if counts.is_empty() {
            self.app
                .notify("Isi jumlah fisik untuk sedikitnya satu produk.", true);
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        let id = report.summary.id.clone();
        let revision = report.summary.revision;
        let idempotency_key =
            self.request_key(serde_json::json!(["counts", &id, revision, &counts]).to_string());
        self.busy.set(true);
        spawn_local(async move {
            let result = api::stocktake_command(
                &auth.token,
                &id,
                "counts",
                &SaveStocktake {
                    idempotency_key,
                    revision,
                    counts,
                },
            )
            .await;
            match result {
                Ok(result) => {
                    self.open_report(result);
                    self.pending.set(None);
                    self.app.notify("Hasil hitung fisik disimpan.", false);
                    self.refresh(None);
                }
                Err(error) => self.app.notify(error.display_message(), true),
            }
            self.busy.set(false);
        });
    }

    fn finalize(self, report: &Stocktake, action: &'static str) {
        if self.busy.get_untracked() || !browser_is_online() {
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        let id = report.summary.id.clone();
        let revision = report.summary.revision;
        let idempotency_key =
            self.request_key(serde_json::json!([action, &id, revision]).to_string());
        self.busy.set(true);
        spawn_local(async move {
            let result = api::stocktake_command(
                &auth.token,
                &id,
                action,
                &FinalizeStocktake {
                    idempotency_key,
                    revision,
                },
            )
            .await;
            match result {
                Ok(result) => {
                    self.open_report(result);
                    self.pending.set(None);
                    self.refresh(None);
                    if action == "apply" {
                        refresh_cloud_views(self.app, auth);
                    }
                }
                Err(error) => self.app.notify(error.display_message(), true),
            }
            self.busy.set(false);
        });
    }
}

fn status_label(status: StocktakeStatus) -> &'static str {
    match status {
        StocktakeStatus::Draft => "Dalam hitung",
        StocktakeStatus::Applied => "Diterapkan",
        StocktakeStatus::Cancelled => "Dibatalkan",
    }
}

#[component]
pub(super) fn StocktakeView() -> impl IntoView {
    let app = expect_context::<AppState>();
    let state = StocktakeState {
        app,
        history: RwSignal::new(None),
        selected: RwSignal::new(None),
        selected_products: RwSignal::new(Vec::new()),
        current_counts: RwSignal::new(BTreeMap::new()),
        busy: RwSignal::new(false),
        pending: RwSignal::new(None),
    };
    let search = RwSignal::new(String::new());
    let note = RwSignal::new(String::new());
    Effect::new(move |_| state.refresh(None));
    view! {
        <section aria-labelledby="stocktake-heading" class="space-y-4">
            <header class="flex flex-wrap justify-between gap-2">
                <h1 id="stocktake-heading" class="text-xl font-bold text-slate-900">"Stok Opname"</h1>
                <button type="button" class="rounded-lg border px-3 py-2 text-sm" on:click=move |_| {
                    state.refresh(None);
                    if let Some(report) = state.selected.get_untracked() { state.show(report.summary.id); }
                }>"Muat ulang"</button>
            </header>
            <button class="rounded-xl bg-teal-800 text-white p-3" type="button" on:click=move |_|{
                app.active_tab.set(super::ActiveTab::Purchases);
            }>"Barang baru datang? Foto nota kulakan →"</button>
            <incoming::Incoming app=app />
            <div class="rounded-xl bg-teal-50 p-4 text-sm space-y-2">
                <strong>"Cocokkan stok sistem dengan barang di rak dan gudang"</strong>
                <p>"Contoh: sistem mencatat 20 botol, tetapi hanya ada 17. Isi 17 pada hitung fisik. Selisihnya −3 botol."</p>
                <details><summary class="cursor-pointer">"Cara menghitung stok"</summary><ol class="list-decimal pl-5 space-y-1">
                    <li>"Pilih produk, isi catatan, lalu tekan Ambil saldo awal untuk mencatat stok sistem saat ini."</li>
                    <li>"Hitung barang dan masukkan jumlah sebenarnya. Isi 0 jika habis. Tekan Simpan hitung fisik untuk melihat selisih."</li>
                    <li>"Periksa semua selisih. Stok baru berubah saat Anda menekan Terapkan ke stok."</li>
                </ol>
                <p>"Lakukan saat toko sepi dan terhubung ke internet. Jika stok atau biaya berubah selama penghitungan, buat lembar baru dan hitung ulang."</p></details>
            </div>
            <Show when=move || matches!(app.sync_mode.get(), newsystem_pos_shared_types::SyncOperatingMode::Offline)>
                <p role="status" class="rounded-lg bg-amber-50 p-3 text-sm text-amber-900">"Untuk mencatat hasil hitung dan menerapkan penyesuaian, hubungkan perangkat ke cloud."</p>
            </Show>
            <div class="grid gap-4 lg:grid-cols-[minmax(17rem,1fr)_minmax(0,2fr)]">
                <div class="space-y-4">
                    <form class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" on:submit=move |event| {
                        event.prevent_default();
                        if !note.get_untracked().trim().is_empty() { state.send_start(note.get_untracked()); }
                    }>
                        <h2 class="font-semibold">"Mulai opname"</h2>
                        <label for="stocktake-search" class="block text-sm">"Cari produk"</label>
                        <input id="stocktake-search" type="search" class="w-full rounded-lg border border-slate-300 p-2"
                            prop:value=move || search.get() on:input=move |event| search.set(event_target_value(&event)) />
                        <fieldset class="max-h-52 space-y-2 overflow-y-auto pr-2">
                            <legend class="text-sm text-slate-600">"Pilih produk yang akan dihitung"</legend>
                            {move || {
                                let query = search.get().trim().to_lowercase();
                                app.products.get().into_iter()
                                    .filter(|product| !product.is_service && product.active && (product.sku.to_lowercase().contains(&query) || product.name.to_lowercase().contains(&query)))
                                    .map(|product| {
                                        let id = product.id.clone();
                                        let on_change = id.clone();
                                        let limit_id = id.clone();
                                        view! {
                                            <label class="flex items-start gap-2 rounded p-1 text-sm">
                                                <input type="checkbox" prop:checked=move || state.selected_products.with(|ids| ids.contains(&id))
                                                    disabled=move || state.selected_products.with(|ids| ids.len() >= MAX_STOCKTAKE_PRODUCTS && !ids.contains(&limit_id))
                                                    on:change=move |event| {
                                                        let checked = event_target_checked(&event);
                                                        state.selected_products.update(|ids| {
                                                            if checked && ids.len() < MAX_STOCKTAKE_PRODUCTS && !ids.contains(&on_change) {
                                                                ids.push(on_change.clone());
                                                            } else if !checked {
                                                                ids.retain(|id| id != &on_change);
                                                            }
                                                        });
                                                    } />
                                                <span>{product.sku} " · " {product.name}</span>
                                            </label>
                                        }
                                    }).collect_view()
                            }}
                        </fieldset>
                        <p class="text-xs text-slate-600">{move || format!("{} dari {} produk dipilih", state.selected_products.get().len(), MAX_STOCKTAKE_PRODUCTS)}</p>
                        <label for="stocktake-note" class="block text-sm">"Catatan opname"</label>
                        <input id="stocktake-note" placeholder="Misalnya, hitung rak depan sebelum buka" required maxlength="300" class="w-full rounded-lg border border-slate-300 p-2"
                            prop:value=move || note.get() on:input=move |event| note.set(event_target_value(&event)) />
                        <button data-testid="stocktake-start" type="submit"
                            disabled=move || state.busy.get() || state.selected_products.get().is_empty() || matches!(app.sync_mode.get(), newsystem_pos_shared_types::SyncOperatingMode::Offline)
                            class="rounded-lg bg-teal-700 px-4 py-2 text-sm font-semibold text-white disabled:opacity-50">"Ambil saldo awal"</button>
                    </form>
                    <section class="rounded-xl border border-slate-200 bg-white p-4" aria-label="Riwayat opname">
                        <h2 class="font-semibold">"Riwayat opname"</h2>
                        {move || state.history.get().map(|page| view! {
                            <ul class="divide-y divide-slate-100">
                                {page.stocktakes.into_iter().map(|stocktake| view! {
                                    <li><button type="button" class="flex w-full flex-wrap justify-between gap-2 py-3 text-left text-sm hover:text-teal-800"
                                        on:click=move |_| state.show(stocktake.id.clone())>
                                        <span><strong>{stocktake.note}</strong><br />{format_wib_timestamp(&stocktake.created_at)}</span>
                                        <span>{status_label(stocktake.status)}</span>
                                    </button></li>
                                }).collect_view()}
                            </ul>
                            {page.next_before.map(|before| view! { <button type="button" class="text-sm font-medium text-teal-800"
                                on:click=move |_| state.refresh(Some(before.clone()))>"Muat opname sebelumnya"</button> })}
                        })}
                    </section>
                </div>
                {move || state.selected.get().map(|report| view! { <StocktakeSheet report=report state=state /> })}
            </div>
        </section>
    }
}

#[component]
fn StocktakeSheet(report: Stocktake, state: StocktakeState) -> impl IntoView {
    let is_draft = report.summary.status == StocktakeStatus::Draft;
    let saved_all = report.lines.iter().all(|line| line.counted_milli.is_some());
    let before_apply = report.clone();
    let before_cancel = report.clone();
    let before_save = report.clone();
    let dirty = Signal::derive(move || {
        before_apply.lines.iter().any(|line| {
            let current = state
                .current_counts
                .with(|values| values.get(&line.product_id).cloned());
            let parsed = current.as_deref().and_then(parse_stocktake_quantity);
            parsed != line.counted_milli
                || current.is_some_and(|value| !value.trim().is_empty() && parsed.is_none())
        })
    });
    let blocked = move || {
        state.busy.get()
            || matches!(
                state.app.sync_mode.get(),
                newsystem_pos_shared_types::SyncOperatingMode::Offline
            )
    };
    let action_report = report.clone();
    view! {
        <section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" aria-labelledby="stocktake-sheet">
            <header class="flex flex-wrap items-center justify-between gap-2">
                <h2 id="stocktake-sheet" class="font-semibold">{report.summary.note}</h2>
                <span data-testid="stocktake-status" class="rounded-full bg-slate-100 px-2.5 py-1 text-xs">{status_label(report.summary.status)}</span>
            </header>
            <form class="space-y-3" on:submit=move |event| { event.prevent_default(); state.send_counts(&before_save); }>
                <ul class="divide-y divide-slate-100">
                    {report.lines.into_iter().map(|line| {
                        let id_for_read = line.product_id.clone();
                        let id_for_write = line.product_id;
                        let label = format!("Fisik {}", line.sku);
                        let input_id = format!("count-{id_for_write}");
                        view! {
                            <li class="grid gap-3 py-3 sm:grid-cols-[minmax(9rem,1fr)_minmax(7rem,1fr)_minmax(0,7rem)]">
                                <span class="text-sm"><strong class="block">{line.sku} " · " {line.name}</strong>
                                    "Saldo sistem " {QuantityMilli(line.book_milli).format_display()} " " {line.unit}</span>
                                <div>
                                    <label class="block text-xs text-slate-600" for=input_id.clone()>{label}</label>
                                    <input id=input_id inputmode="decimal" class="w-full rounded-lg border border-slate-300 p-2 text-sm"
                                        disabled=!is_draft prop:value=move || state.current_counts.with(|values| values.get(&id_for_read).cloned().unwrap_or_default())
                                        on:input=move |event| { state.current_counts.update(|values| {
                                            values.insert(id_for_write.clone(), event_target_value(&event));
                                        }); } />
                                </div>
                                <span class="text-sm"><span class="block text-xs text-slate-600">"Selisih tersimpan"</span>
                                    {line.difference_milli.map(|quantity| QuantityMilli(quantity).format_display()).unwrap_or_else(|| "—".into())}</span>
                            </li>
                        }
                    }).collect_view()}
                </ul>
                {is_draft.then(|| view! {
                    <div class="flex flex-wrap gap-2">
                        <button data-testid="stocktake-save" type="submit" disabled=move || blocked() || !dirty.get()
                            class="rounded-lg border border-teal-700 px-4 py-2 text-sm font-medium text-teal-800 disabled:opacity-50">"Simpan hitung fisik"</button>
                        <button data-testid="stocktake-apply" type="button" disabled=move || blocked() || !saved_all || dirty.get()
                            class="rounded-lg bg-teal-700 px-4 py-2 text-sm font-semibold text-white disabled:opacity-50"
                            on:click=move |_| state.finalize(&action_report, "apply")>"Terapkan ke stok"</button>
                        <button type="button" disabled=blocked class="rounded-lg border border-slate-300 px-4 py-2 text-sm disabled:opacity-50"
                            on:click=move |_| state.finalize(&before_cancel, "cancel")>"Batalkan lembar"</button>
                    </div>
                })}
            </form>
        </section>
    }
}
