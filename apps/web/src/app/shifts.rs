use leptos::prelude::*;
use newsystem_pos_domain::{can_supervise_cashier_shifts, MAX_CASHIER_COUNT_IDR};
use newsystem_pos_shared_types::{
    format_wib_timestamp, new_uuid_v7, ApproveCashierShift, CashierEntryKind, CashierMovementKind,
    CashierShift, CashierShiftDetail, CashierShiftList, CashierShiftStatus, CloseCashierShift,
    MoneyIdr, OpenCashierShift, RecordCashierMovement,
};
use wasm_bindgen_futures::spawn_local;

use crate::api;

use super::{browser_is_online, update_active_shift, AppState};

#[derive(Clone, Copy)]
struct ShiftViewState {
    app: AppState,
    list: RwSignal<Option<CashierShiftList>>,
    detail: RwSignal<Option<CashierShiftDetail>>,
    pending: RwSignal<Option<(ShiftCommand, String)>>,
    busy: RwSignal<bool>,
}

#[derive(Clone, PartialEq, Eq)]
enum ShiftCommand {
    Open(i64),
    Movement(String, CashierMovementKind, i64, String),
    Close(String, i64),
    Approve(String, String),
}

impl ShiftCommand {
    async fn send(self, token: &str, key: String) -> Result<CashierShift, api::ApiError> {
        match self {
            Self::Open(opening_cash_idr) => {
                api::open_cashier_shift(
                    token,
                    &OpenCashierShift {
                        idempotency_key: key,
                        opening_cash_idr,
                    },
                )
                .await
            }
            Self::Movement(id, kind, amount_idr, note) => {
                api::record_cashier_movement(
                    token,
                    &id,
                    &RecordCashierMovement {
                        idempotency_key: key,
                        kind,
                        amount_idr,
                        note,
                    },
                )
                .await
            }
            Self::Close(id, actual_cash_idr) => {
                api::close_cashier_shift(
                    token,
                    &id,
                    &CloseCashierShift {
                        idempotency_key: key,
                        actual_cash_idr,
                    },
                )
                .await
            }
            Self::Approve(id, note) => {
                api::approve_cashier_shift(
                    token,
                    &id,
                    &ApproveCashierShift {
                        idempotency_key: key,
                        note,
                    },
                )
                .await
            }
        }
    }
}

impl ShiftViewState {
    fn refresh(self, before: Option<String>) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match api::fetch_cashier_shifts(&auth.token, before.as_deref()).await {
                Ok(mut snapshot) => {
                    update_active_shift(
                        self.app,
                        &auth,
                        snapshot.active_shift.as_ref().map(|shift| shift.id.clone()),
                    )
                    .await;
                    if before.is_some() {
                        self.list.update(|list| {
                            if let Some(previous) = list.take() {
                                let mut earlier = previous.shifts;
                                earlier.append(&mut snapshot.shifts);
                                snapshot.shifts = earlier;
                            }
                            *list = Some(snapshot);
                        });
                    } else {
                        self.list.set(Some(snapshot));
                    }
                }
                Err(error) => self.app.notify(error.display_message(), true),
            }
        });
    }

    fn detail(self, id: String, before: Option<String>) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match api::fetch_cashier_shift(&auth.token, &id, before.as_deref()).await {
                Ok(mut newest) => self.detail.update(|current| {
                    if let Some(mut older) = current.take() {
                        if before.is_some() && older.shift.id == newest.shift.id {
                            older.entries.append(&mut newest.entries);
                            newest.entries = older.entries;
                        }
                    }
                    *current = Some(newest);
                }),
                Err(error) => self.app.notify(error.display_message(), true),
            }
        });
    }

    fn submit(self, command: ShiftCommand) {
        if self.busy.get_untracked() || !browser_is_online() {
            return;
        }
        if matches!(command, ShiftCommand::Close(..)) && !self.app.outbox.get_untracked().is_empty()
        {
            self.app.notify(
                "Sinkronkan transaksi yang masih antre sebelum menutup shift.",
                true,
            );
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        let key = match self.pending.get_untracked() {
            Some((previous, key)) if previous == command => key,
            _ => new_uuid_v7(),
        };
        self.pending.set(Some((command.clone(), key.clone())));
        self.busy.set(true);
        spawn_local(async move {
            match command.send(&auth.token, key).await {
                Ok(shift) => {
                    self.pending.set(None);
                    if shift.cashier_user_id == auth.user_id {
                        let active =
                            (shift.status == CashierShiftStatus::Open).then(|| shift.id.clone());
                        update_active_shift(self.app, &auth, active).await;
                    }
                    self.app.notify("Perubahan shift disimpan.", false);
                    self.refresh(None);
                    self.detail(shift.id, None);
                }
                Err(error) => self.app.notify(error.display_message(), true),
            }
            self.busy.set(false);
        });
    }
}

fn status_label(status: CashierShiftStatus) -> &'static str {
    match status {
        CashierShiftStatus::Open => "Terbuka",
        CashierShiftStatus::Review => "Menunggu persetujuan",
        CashierShiftStatus::Closed => "Selesai",
    }
}

fn describe_entry(kind: CashierEntryKind) -> &'static str {
    match kind {
        CashierEntryKind::Sale => "Penjualan tunai",
        CashierEntryKind::Refund => "Refund tunai",
        CashierEntryKind::Deposit => "Setoran kas",
        CashierEntryKind::Withdrawal => "Penarikan kas",
    }
}

#[component]
pub(super) fn CashierShiftsView() -> impl IntoView {
    let app = expect_context::<AppState>();
    let state = ShiftViewState {
        app,
        list: RwSignal::new(None),
        detail: RwSignal::new(None),
        pending: RwSignal::new(None),
        busy: RwSignal::new(false),
    };
    let opening = RwSignal::new("0".to_owned());
    Effect::new(move |_| state.refresh(None));

    view! {
        <section aria-labelledby="shift-title" class="space-y-4">
            <header class="flex flex-wrap items-center justify-between gap-3">
                <h1 id="shift-title" class="text-xl font-bold text-slate-900">"Shift Kasir"</h1>
                <button type="button" class="rounded-lg border px-3 py-2 text-sm" on:click=move |_| {
                    state.refresh(None);
                    if let Some(report) = state.detail.get_untracked() { state.detail(report.shift.id, None); }
                }>"Muat ulang"</button>
            </header>
            <Show when=move || matches!(app.sync_mode.get(), newsystem_pos_shared_types::SyncOperatingMode::Offline)>
                <p role="status" class="rounded-lg bg-amber-50 p-3 text-sm text-amber-900">
                    "Pengelolaan shift perlu koneksi. Kasir tetap bisa menyimpan transaksi offline."
                </p>
            </Show>
            <div class="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
                <div class="space-y-4">
                    {move || state.list.get().map(|list| {
                        if let Some(shift) = list.active_shift {
                            view! { <ActiveCashierShift shift=shift state=state /> }.into_any()
                        } else {
                            view! {
                                <form class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" on:submit=move |event| {
                                    event.prevent_default();
                                    if let Ok(amount) = opening.get_untracked().parse() { state.submit(ShiftCommand::Open(amount)); }
                                }>
                                    <h2 class="font-semibold">"Buka shift"</h2>
                                    <label for="shift-opening-cash" class="block text-sm font-medium">"Saldo awal (Rp)"</label>
                                    <input id="shift-opening-cash" data-testid="shift-opening-cash" type="number" min="0" max=MAX_CASHIER_COUNT_IDR
                                        step="1" required class="w-full rounded-lg border border-slate-300 p-2"
                                        prop:value=move || opening.get() on:input=move |event| opening.set(event_target_value(&event)) />
                                    <button data-testid="shift-open" type="submit"
                                        disabled=move || state.busy.get() || matches!(app.sync_mode.get(), newsystem_pos_shared_types::SyncOperatingMode::Offline)
                                        class="rounded-lg bg-teal-700 px-4 py-2 text-sm font-semibold text-white disabled:opacity-50">"Buka shift"</button>
                                </form>
                            }.into_any()
                        }
                    })}
                    <section aria-labelledby="shift-history" class="rounded-xl border border-slate-200 bg-white p-4">
                        <h2 id="shift-history" class="font-semibold">"Riwayat shift"</h2>
                        {move || state.list.get().map(|list| {
                            let next = list.next_before;
                            view! {
                                <p class:hidden=!list.shifts.is_empty() class="mt-2 text-sm text-slate-500">"Belum ada shift."</p>
                                <ul class="divide-y divide-slate-100">
                                    <For each=move || list.shifts.clone() key=|shift| (shift.id.clone(), shift.status as u8)
                                        children=move |shift| {
                                            let id = shift.id;
                                            view! {
                                                <li>
                                                    <button type="button" class="flex w-full items-center justify-between gap-3 rounded py-3 text-left text-sm hover:bg-slate-50"
                                                        on:click=move |_| state.detail(id.clone(), None)>
                                                        <span><strong>{shift.cashier_name}</strong><br />
                                                            <time datetime=shift.opened_at.clone()>{format_wib_timestamp(&shift.opened_at)}</time></span>
                                                        <span class="text-slate-600">{status_label(shift.status)}</span>
                                                    </button>
                                                </li>
                                            }
                                        }
                                    />
                                </ul>
                                {next.map(|value| view! { <button type="button" class="mt-2 text-sm font-medium text-teal-800"
                                    on:click=move |_| state.refresh(Some(value.clone()))>"Muat shift sebelumnya"</button> })}
                            }
                        })}
                    </section>
                </div>
                {move || state.detail.get().map(|detail| view! { <CashierShiftReport detail=detail state=state /> })}
            </div>
        </section>
    }
}

#[component]
fn ActiveCashierShift(shift: CashierShift, state: ShiftViewState) -> impl IntoView {
    let movement_amount = RwSignal::new(String::new());
    let movement_note = RwSignal::new(String::new());
    let withdrawal = RwSignal::new(false);
    let actual_cash = RwSignal::new(String::new());
    let movement_shift = shift.id.clone();
    let close_shift = shift.id.clone();
    let blocked = move || {
        state.busy.get()
            || matches!(
                state.app.sync_mode.get(),
                newsystem_pos_shared_types::SyncOperatingMode::Offline
            )
    };
    view! {
        <section aria-labelledby="shift-active-title" class="space-y-4 rounded-xl border border-slate-200 bg-white p-4">
            <header class="flex flex-wrap items-center justify-between gap-3">
                <h2 id="shift-active-title" class="font-semibold">"Shift aktif"</h2>
                <button type="button" class="text-sm font-medium text-teal-800" on:click=move |_| state.detail(shift.id.clone(), None)>
                    "Lihat rincian"
                </button>
            </header>
            <div class="rounded-lg bg-teal-50 p-3 text-teal-950">
                <p class="text-sm">"Kas yang diharapkan"</p>
                <strong data-testid="shift-expected" class="text-xl tabular-nums">{MoneyIdr(shift.expected_cash_idr).format_idr()}</strong>
            </div>
            <form class="grid gap-2 border-b border-slate-100 pb-4" on:submit=move |event| {
                event.prevent_default();
                if let Ok(amount) = movement_amount.get_untracked().parse() {
                    let kind = if withdrawal.get_untracked() { CashierMovementKind::Withdrawal } else { CashierMovementKind::Deposit };
                    state.submit(ShiftCommand::Movement(movement_shift.clone(), kind, amount, movement_note.get_untracked()));
                }
            }>
                <label for="drawer-operation" class="text-sm font-medium">"Pergerakan kas"</label>
                <select id="drawer-operation" data-testid="drawer-operation" class="rounded-lg border border-slate-300 p-2"
                    on:change=move |event| withdrawal.set(event_target_value(&event) == "withdraw")>
                    <option value="deposit">"Setoran dari kas cadangan"</option><option value="withdraw">"Penarikan ke kas cadangan"</option>
                </select>
                <label for="drawer-amount" class="text-sm">"Nominal (Rp)"</label>
                <input id="drawer-amount" type="number" min="1" max=MAX_CASHIER_COUNT_IDR step="1" required
                    class="rounded-lg border border-slate-300 p-2" on:input=move |event| movement_amount.set(event_target_value(&event)) />
                <label for="drawer-note" class="text-sm">"Alasan"</label>
                <input id="drawer-note" maxlength="300" required class="rounded-lg border border-slate-300 p-2"
                    on:input=move |event| movement_note.set(event_target_value(&event)) />
                <button data-testid="drawer-submit" type="submit" disabled=blocked
                    class="justify-self-start rounded-lg border border-teal-700 px-4 py-2 text-sm font-semibold text-teal-800 disabled:opacity-50">"Simpan pergerakan"</button>
            </form>
            <form class="grid gap-2" on:submit=move |event| {
                event.prevent_default();
                if let Ok(amount) = actual_cash.get_untracked().parse() {
                    state.submit(ShiftCommand::Close(close_shift.clone(), amount));
                }
            }>
                <label for="shift-actual-cash" class="text-sm font-medium">"Kas fisik saat tutup (Rp)"</label>
                <input id="shift-actual-cash" type="number" min="0" max=MAX_CASHIER_COUNT_IDR step="1" required
                    class="rounded-lg border border-slate-300 p-2" on:input=move |event| actual_cash.set(event_target_value(&event)) />
                <Show when=move || !state.app.outbox.get().is_empty()>
                    <p class="text-sm text-amber-800">"Sinkronkan transaksi yang masih antre sebelum menutup shift."</p>
                </Show>
                <button data-testid="shift-close" type="submit" disabled=move || blocked() || !state.app.outbox.get().is_empty()
                    class="justify-self-start rounded-lg bg-slate-900 px-4 py-2 text-sm font-semibold text-white disabled:opacity-50">"Tutup shift"</button>
            </form>
        </section>
    }
}

#[component]
fn CashierShiftReport(detail: CashierShiftDetail, state: ShiftViewState) -> impl IntoView {
    let shift = detail.shift;
    let note = RwSignal::new(String::new());
    let approval_id = shift.id.clone();
    let approval_allowed = shift.status == CashierShiftStatus::Review
        && state.app.auth.get_untracked().is_some_and(|auth| {
            auth.user_id != shift.cashier_user_id && can_supervise_cashier_shifts(auth.role)
        });
    let rows = [
        ("Saldo awal", shift.opening_cash_idr),
        ("Penjualan tunai", shift.sales_idr),
        ("Refund tunai", shift.refunds_idr),
        ("Setoran", shift.deposits_idr),
        ("Penarikan", shift.withdrawals_idr),
        ("Kas yang diharapkan", shift.expected_cash_idr),
        (
            "Penjualan offline diterima setelah tutup",
            shift.late_sales_idr,
        ),
    ];
    let formatted_actual = shift
        .actual_cash_idr
        .map(|amount| MoneyIdr(amount).format_idr());
    let formatted_difference = shift
        .discrepancy_idr
        .map(|amount| MoneyIdr(amount).format_idr());
    view! {
        <section aria-labelledby="shift-report" class="rounded-xl border border-slate-200 bg-white p-4">
            <header class="mb-3 flex flex-wrap items-center justify-between gap-2">
                <h2 id="shift-report" class="font-semibold">"Rincian shift · " {shift.cashier_name}</h2>
                <span data-testid="shift-report-status" class="rounded-full bg-slate-100 px-2.5 py-1 text-xs font-medium">{status_label(shift.status)}</span>
            </header>
            <dl class="space-y-1 text-sm">
                {rows.into_iter().map(|(label, amount)| view! {
                    <div class="flex flex-wrap justify-between gap-2"><dt>{label}</dt><dd class="tabular-nums">{MoneyIdr(amount).format_idr()}</dd></div>
                }).collect_view()}
                {formatted_actual.map(|actual| view! { <div class="flex justify-between gap-2"><dt>"Kas fisik"</dt><dd>{actual}</dd></div> })}
                {formatted_difference.map(|difference| view! { <div class="flex justify-between gap-2 font-semibold"><dt>"Selisih"</dt><dd data-testid="shift-discrepancy">{difference}</dd></div> })}
            </dl>
            {shift.approval_note.map(|approval| view! {
                <p class="mt-3 rounded-lg bg-emerald-50 p-2 text-sm text-emerald-950">"Catatan persetujuan · " {approval}</p>
            })}
            {approval_allowed.then(|| view! {
                <form class="mt-4 grid gap-2" on:submit=move |event| {
                    event.prevent_default();
                    state.submit(ShiftCommand::Approve(approval_id.clone(), note.get_untracked()));
                }>
                    <label for="shift-approval-note" class="text-sm font-medium">"Alasan persetujuan selisih"</label>
                    <input id="shift-approval-note" maxlength="300" required class="rounded-lg border border-slate-300 p-2"
                        on:input=move |event| note.set(event_target_value(&event)) />
                    <button data-testid="shift-approve" type="submit" disabled=move || state.busy.get()
                        class="justify-self-start rounded-lg bg-teal-700 px-4 py-2 text-sm font-semibold text-white disabled:opacity-50">"Setujui selisih"</button>
                </form>
            })}
            <h3 class="mt-5 mb-2 font-medium">"Catatan kas"</h3>
            <ul class="divide-y divide-slate-100 text-sm">
                {detail.entries.into_iter().map(|entry| view! {
                    <li class="flex flex-wrap justify-between gap-2 py-2">
                        <span>{describe_entry(entry.kind)} {entry.late.then_some(" · Sync setelah tutup")}
                            <small class="block text-slate-600">{entry.note}</small></span>
                        <span class="tabular-nums">{MoneyIdr(entry.amount_idr).format_idr()}</span>
                    </li>
                }).collect_view()}
            </ul>
            {detail.next_before.map(|value| view! { <button type="button" class="mt-2 text-sm font-medium text-teal-800"
                on:click=move |_| state.detail(shift.id.clone(), Some(value.clone()))>"Muat catatan sebelumnya"</button> })}
        </section>
    }
}
