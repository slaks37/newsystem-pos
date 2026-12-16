use leptos::prelude::*;
use newsystem_pos_domain::normalize_expense;
use newsystem_pos_shared_types::{
    format_wib_timestamp, new_uuid_v7, CreateExpense, ExpenseCategory, ExpenseDetails,
    ExpenseEntry, ExpenseFunding, ExpensePage, MoneyIdr, PeriodFinanceSummary, ReverseExpense,
    SyncOperatingMode,
};
use wasm_bindgen_futures::spawn_local;

use crate::api;

use super::{browser_is_online, refresh_cloud_views, AppState};

const FIELD: &str = "min-w-0 rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm";
const PRIMARY: &str =
    "rounded-lg bg-teal-800 px-3 py-2 text-sm font-semibold text-white disabled:opacity-50";
const SECONDARY: &str =
    "rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium disabled:opacity-50";
const CATEGORIES: [(ExpenseCategory, &str); 6] = [
    (ExpenseCategory::Rent, "Sewa"),
    (ExpenseCategory::Utilities, "Utilitas"),
    (ExpenseCategory::Supplies, "Perlengkapan"),
    (ExpenseCategory::Transport, "Transportasi"),
    (ExpenseCategory::Services, "Jasa"),
    (ExpenseCategory::Other, "Lainnya"),
];

fn category_label(category: ExpenseCategory) -> &'static str {
    CATEGORIES
        .iter()
        .find(|(value, _)| *value == category)
        .map(|(_, label)| *label)
        .unwrap_or("Lainnya")
}

pub(super) fn today_wib() -> String {
    const WIB_OFFSET_MS: f64 = 7.0 * 60.0 * 60.0 * 1000.0;
    let local = js_sys::Date::new(&(js_sys::Date::now() + WIB_OFFSET_MS).into());
    local
        .to_iso_string()
        .as_string()
        .unwrap_or_default()
        .chars()
        .take(10)
        .collect()
}

#[derive(Clone, Copy)]
struct ExpenseWorkspace {
    app: AppState,
    history: RwSignal<Option<ExpensePage>>,
    reverse: RwSignal<Option<ExpenseEntry>>,
    busy: RwSignal<bool>,
    pending: RwSignal<Option<(String, String)>>,
    from: RwSignal<String>,
    through: RwSignal<String>,
    period: RwSignal<Option<PeriodFinanceSummary>>,
}

impl ExpenseWorkspace {
    fn load_history(self, cursor: Option<String>) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match api::list_expenses(&auth.token, cursor.as_deref()).await {
                Ok(mut page) => self.history.update(|current| {
                    if cursor.is_some() {
                        if let Some(mut previous) = current.take() {
                            previous.expenses.append(&mut page.expenses);
                            page.expenses = previous.expenses;
                        }
                    }
                    *current = Some(page);
                }),
                Err(error) => self.app.notify(error.display_message(), true),
            }
        });
    }

    fn load_period(self) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        let from = self.from.get_untracked();
        let through = self.through.get_untracked();
        spawn_local(async move {
            match api::period_finance(&auth.token, &from, &through).await {
                Ok(report) => self.period.set(Some(report)),
                Err(error) => self.app.notify(error.display_message(), true),
            }
        });
    }

    fn can_submit(self) -> bool {
        !self.busy.get_untracked() && browser_is_online()
    }

    fn disabled(self) -> bool {
        self.busy.get() || matches!(self.app.sync_mode.get(), SyncOperatingMode::Offline)
    }

    fn key(self, fingerprint: String) -> String {
        if let Some((previous, key)) = self.pending.get_untracked() {
            if previous == fingerprint {
                return key;
            }
        }
        let key = new_uuid_v7();
        self.pending.set(Some((fingerprint, key.clone())));
        key
    }

    fn refresh(self) {
        self.pending.set(None);
        self.load_history(None);
        self.load_period();
        if let Some(auth) = self.app.auth.get_untracked() {
            refresh_cloud_views(self.app, auth);
        }
    }
}

#[component]
pub(super) fn ExpensesView(can_edit: bool) -> impl IntoView {
    let today = today_wib();
    let start = format!("{}-01", today.get(..7).unwrap_or_default());
    let workspace = ExpenseWorkspace {
        app: expect_context::<AppState>(),
        history: RwSignal::new(None),
        reverse: RwSignal::new(None),
        busy: RwSignal::new(false),
        pending: RwSignal::new(None),
        from: RwSignal::new(start),
        through: RwSignal::new(today),
        period: RwSignal::new(None),
    };
    Effect::new(move |_| {
        workspace.load_history(None);
        workspace.load_period();
    });
    view! {
        <section class="space-y-4" aria-labelledby="expenses-title">
            <h1 id="expenses-title" class="text-xl font-bold">"Biaya operasional"</h1>
            <PeriodSummary workspace=workspace />
            <div class="grid items-start gap-4 lg:grid-cols-2">
                <section class="rounded-xl border border-slate-200 bg-white p-4" aria-label="Riwayat biaya">
                    <h2 class="font-semibold">"Riwayat biaya"</h2>
                    {move || workspace.history.get().map(|page| view! {
                        <p class:hidden=!page.expenses.is_empty() class="py-3 text-sm text-slate-600">"Belum ada biaya tercatat."</p>
                        <ul class="divide-y divide-slate-100">
                            {page.expenses.into_iter().map(|entry| {
                                let initial = entry.clone();
                                let can_reverse = can_edit && entry.reversed_at.is_none();
                                view! {
                                    <li class="space-y-1 py-3 text-sm">
                                        <div class="flex flex-wrap justify-between gap-2">
                                            <strong>{entry.details.description}</strong>
                                            <span>{MoneyIdr(entry.details.amount_idr).format_idr()}</span>
                                        </div>
                                        <p class="text-slate-600">{format!("{} · {} · {}",
                                            category_label(entry.details.category), entry.details.document_reference,
                                            format_wib_timestamp(&entry.recorded_at))}</p>
                                        <p>{match entry.details.funding {
                                            ExpenseFunding::Bank => "Pembayaran bank tercatat",
                                            ExpenseFunding::Payable => "Utang operasional",
                                        }}</p>
                                        {entry.reversal_reason.map(|reason| view! {
                                            <p class="text-amber-900">"Dibalik · " {reason}</p>
                                        })}
                                        {can_reverse.then(|| view! {
                                            <button type="button" class=SECONDARY disabled=move || workspace.disabled()
                                               on:click=move |_| workspace.reverse.set(Some(initial.clone()))>"Balik biaya"</button>
                                        })}
                                    </li>
                                }
                            }).collect_view()}
                        </ul>
                        {page.next_before.map(|cursor| view! {
                            <button type="button" class=SECONDARY on:click=move |_| workspace.load_history(Some(cursor.clone()))>
                                "Muat riwayat berikutnya"
                            </button>
                        })}
                    })}
                </section>
                {can_edit.then(|| view! {
                    {move || match workspace.reverse.get() {
                        Some(entry) => view! { <ReverseForm workspace=workspace entry=entry /> }.into_any(),
                        None => view! { <ExpenseForm workspace=workspace /> }.into_any(),
                    }}
                })}
            </div>
        </section>
    }
}

#[component]
fn PeriodSummary(workspace: ExpenseWorkspace) -> impl IntoView {
    view! {
        <section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" aria-label="Ringkasan periode">
            <h2 class="font-semibold">"Ringkasan periode (WIB)"</h2>
            <form class="flex flex-wrap items-end gap-2" on:submit=move |event| {
                event.prevent_default();
                workspace.load_period();
            }>
                <label class="grid gap-1 text-sm">"Dari"
                    <input type="date" required class=FIELD prop:value=move || workspace.from.get()
                        on:input=move |event| workspace.from.set(event_target_value(&event)) />
                </label>
                <label class="grid gap-1 text-sm">"Sampai"
                    <input type="date" required class=FIELD prop:value=move || workspace.through.get()
                        on:input=move |event| workspace.through.set(event_target_value(&event)) />
                </label>
                <button type="submit" class=SECONDARY>"Tampilkan"</button>
            </form>
            {move || workspace.period.get().map(|report| view! {
                <p class="text-sm text-slate-600">{format!("{} – {}", report.from, report.through)}</p>
                <dl class="grid grid-cols-2 gap-2 sm:grid-cols-3">
                    {[
                        ("Penjualan neto",report.net_sales_idr), ("HPP",report.cogs_idr), ("Laba kotor",report.gross_profit_idr),
                        ("Biaya operasional",report.operating_expenses_idr), ("Laba setelah biaya",report.profit_after_expenses_idr),
                        ("Perubahan kas",report.cash_ledger_net_idr), ("Perubahan bank",report.bank_ledger_net_idr),
                    ].into_iter().map(|(label,amount)| view! {
                        <div class="rounded-lg bg-slate-50 p-3">
                            <dt class="text-sm text-slate-600">{label}</dt>
                            <dd class="font-semibold tabular-nums">{MoneyIdr(amount).format_idr()}</dd>
                        </div>
                    }).collect_view()}
                </dl>
            })}
        </section>
    }
}

#[component]
fn ExpenseForm(workspace: ExpenseWorkspace) -> impl IntoView {
    let description = RwSignal::new(String::new());
    let document = RwSignal::new(String::new());
    let amount = RwSignal::new(String::new());
    let category = RwSignal::new(ExpenseCategory::Rent);
    let funding = RwSignal::new(ExpenseFunding::Bank);
    view! {
        <form class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" on:submit=move |event| {
            event.prevent_default();
            if !workspace.can_submit() { return; }
            let Some(auth) = workspace.app.auth.get_untracked() else { return };
            let Ok(amount_idr) = amount.get_untracked().trim().parse() else {
                workspace.app.notify("Masukkan nominal rupiah tanpa pemisah.", true);
                return;
            };
            let details = ExpenseDetails {
                amount_idr, category: category.get_untracked(), funding: funding.get_untracked(),
                description: description.get_untracked(), document_reference: document.get_untracked(),
            };
            let details = match normalize_expense(details) {
                Ok(valid) => valid,
                Err(error) => { workspace.app.notify(error.to_string(), true); return; }
            };
            let idempotency_key = workspace.key(serde_json::json!(["create", &details]).to_string());
            workspace.busy.set(true);
            spawn_local(async move {
                match api::create_expense(&auth.token, &CreateExpense { idempotency_key, details }).await {
                    Ok(_) => {
                        description.set(String::new());
                        document.set(String::new());
                        amount.set(String::new());
                        workspace.refresh();
                        workspace.app.notify("Biaya tercatat.", false);
                    }
                    Err(error) => workspace.app.notify(error.display_message(), true),
                }
                workspace.busy.set(false);
            });
        }>
            <h2 class="font-semibold">"Catat biaya"</h2>
            <fieldset disabled=move || workspace.disabled() class="grid gap-3 sm:grid-cols-2">
                <label class="grid gap-1 text-sm sm:col-span-2">"Deskripsi"
                    <input class=FIELD required maxlength="200" prop:value=move || description.get()
                        on:input=move |event| description.set(event_target_value(&event)) />
                </label>
                <label class="grid gap-1 text-sm">"Nominal (Rp)"
                    <input class=FIELD required maxlength="13" inputmode="numeric" prop:value=move || amount.get()
                        on:input=move |event| amount.set(event_target_value(&event)) />
                </label>
                <label class="grid gap-1 text-sm">"Kategori"
                    <select class=FIELD data-testid="expense-category" on:change=move |event| {
                        let value = event_target_value(&event);
                        if let Some((found, _)) = CATEGORIES.iter().find(|(category, _)| category.as_str() == value) {
                            category.set(*found);
                        }
                    }>
                        {CATEGORIES.into_iter().map(|(value,label)| view! { <option value=value.as_str()>{label}</option> }).collect_view()}
                    </select>
                </label>
                <label class="grid gap-1 text-sm">"Pencatatan pembayaran"
                    <select class=FIELD data-testid="expense-funding" on:change=move |event| funding.set(
                        if event_target_value(&event) == "PAYABLE" { ExpenseFunding::Payable } else { ExpenseFunding::Bank }
                    )>
                        <option value="BANK">"Pembayaran bank sudah dilakukan"</option>
                        <option value="PAYABLE">"Belum dibayar (utang)"</option>
                    </select>
                </label>
                <label class="grid gap-1 text-sm">"Referensi bukti"
                    <input class=FIELD required maxlength="100" prop:value=move || document.get()
                        on:input=move |event| document.set(event_target_value(&event)) />
                </label>
                <button type="submit" class=PRIMARY>"Simpan biaya"</button>
            </fieldset>
        </form>
    }
}

#[component]
fn ReverseForm(workspace: ExpenseWorkspace, entry: ExpenseEntry) -> impl IntoView {
    let reason = RwSignal::new(String::new());
    let id = entry.id;
    view! {
        <form class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" on:submit=move |event| {
            event.prevent_default();
            if !workspace.can_submit() { return; }
            let Some(auth) = workspace.app.auth.get_untracked() else { return };
            let reason = reason.get_untracked();
            let id = id.clone();
            let idempotency_key = workspace.key(serde_json::json!(["reverse", &id, &reason]).to_string());
            workspace.busy.set(true);
            spawn_local(async move {
                match api::reverse_expense(&auth.token, &id, &ReverseExpense { idempotency_key, reason }).await {
                    Ok(_) => {
                        workspace.reverse.set(None);
                        workspace.refresh();
                        workspace.app.notify("Jurnal pembalik tercatat.", false);
                    }
                    Err(error) => workspace.app.notify(error.display_message(), true),
                }
                workspace.busy.set(false);
            });
        }>
            <h2 class="font-semibold">"Balik pencatatan biaya"</h2>
            <p class="text-sm">{entry.details.description} " · " {MoneyIdr(entry.details.amount_idr).format_idr()}</p>
            <label class="grid gap-1 text-sm">"Alasan pembalik"
                <input class=FIELD required maxlength="200" on:input=move |event| reason.set(event_target_value(&event)) />
            </label>
            <button type="submit" class=PRIMARY disabled=move || workspace.disabled()>"Simpan jurnal pembalik"</button>
            <button type="button" class=SECONDARY disabled=move || workspace.busy.get()
                on:click=move |_| workspace.reverse.set(None)>"Kembali"</button>
        </form>
    }
}
