pub(super) mod business;
pub(super) mod journey_plan;
mod operations;
mod progression;

use leptos::prelude::*;
use newsystem_pos_domain::normalize_growth_target;
use newsystem_pos_shared_types::{
    format_wib_timestamp, new_uuid_v7, CreateGrowthTarget, GrowthProfile, GrowthTarget, MoneyIdr,
    SyncOperatingMode,
};
use wasm_bindgen_futures::spawn_local;

use super::{browser_is_online, score::GrowthScorePanel, ActiveTab, AppState};
use crate::api;

const FIELD: &str = "min-h-11 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm";
const BUTTON: &str = "min-h-11 rounded-lg border border-slate-300 bg-white px-3 text-sm font-semibold disabled:opacity-50";
const PRIMARY: &str = "min-h-11 rounded-lg border border-black bg-[#FFC800] px-4 text-sm font-extrabold text-black disabled:opacity-50";

fn percent(bps: i64) -> String {
    let sign = if bps < 0 { "-" } else { "" };
    let abs = bps.unsigned_abs();
    format!("{sign}{},{:02}%", abs / 100, abs % 100)
}

fn parse_percent(input: &str) -> Option<i64> {
    let text = input.trim();
    let (whole, decimal) = text.split_once([',', '.']).unwrap_or((text, ""));
    if whole.is_empty()
        || !whole.bytes().all(|ch| ch.is_ascii_digit())
        || decimal.len() > 2
        || !decimal.bytes().all(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    let whole = whole.parse::<i64>().ok()?.checked_mul(100)?;
    let fraction = match decimal.len() {
        0 => 0,
        1 => decimal.parse::<i64>().ok()? * 10,
        _ => decimal.parse().ok()?,
    };
    whole.checked_add(fraction)
}

#[derive(Clone, Copy)]
pub(super) struct GrowthWorkspace {
    app: AppState,
    data: RwSignal<Option<GrowthProfile>>,
    loading: RwSignal<bool>,
    pending: RwSignal<bool>,
    status: RwSignal<Option<(String, bool)>>,
}

impl GrowthWorkspace {
    fn reload(self) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        if self.loading.get_untracked() {
            return;
        }
        self.loading.set(true);
        spawn_local(async move {
            match api::growth_profile(&auth.token).await {
                Ok(data) => self.data.set(Some(data)),
                Err(error) => self.status.set(Some((error.display_message(), true))),
            }
            self.loading.set(false);
        });
    }

    fn unavailable(self) -> bool {
        self.pending.get()
            || self.loading.get()
            || self.app.sync_mode.get() == SyncOperatingMode::Offline
    }

    fn archive(self, id: String) {
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        if !browser_is_online() || self.pending.get_untracked() || self.loading.get_untracked() {
            return;
        }
        self.pending.set(true);
        spawn_local(async move {
            match api::archive_growth_target(&auth.token, &id).await {
                Ok(()) => {
                    self.status.set(Some(("Target diarsipkan.".into(), false)));
                    self.reload();
                }
                Err(error) => self.status.set(Some((error.display_message(), true))),
            }
            self.pending.set(false);
        });
    }
}

#[component]
pub(super) fn GrowthView() -> impl IntoView {
    let workspace = GrowthWorkspace {
        app: expect_context::<AppState>(),
        data: RwSignal::new(None),
        loading: RwSignal::new(false),
        pending: RwSignal::new(false),
        status: RwSignal::new(None),
    };
    Effect::new(move |_| workspace.reload());
    let refresh_operations = RwSignal::new(0);

    view! {
        <section class="space-y-4" data-testid="growth-workspace" aria-labelledby="growth-title">
            <header class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white p-4 md:p-6">
                <div>
                    <h1 id="growth-title" class="text-2xl font-extrabold">"Naik Kelas"</h1>
                    <p class="mt-1 text-sm text-slate-600">"Lihat bukti dari transaksi yang telah diterima POS. Tentukan target sesuai kondisi bisnismu."</p>
                </div>
                <button type="button" class=BUTTON on:click=move |_| {
                    workspace.status.set(None);
                    workspace.reload();
                } disabled=move || workspace.loading.get() || workspace.pending.get()>
                    "Muat ulang perkembangan"
                </button>
            </header>

            <div aria-live="polite">
                {move || workspace.loading.get().then_some("Memuat perkembangan…")}
                {move || workspace.status.get().map(|(message, failed)| view! {
                    <p class=if failed { "text-sm text-rose-800" } else { "text-sm text-emerald-800" }>{message}</p>
                })}
            </div>
            <Show when=move || workspace.app.sync_mode.get() == SyncOperatingMode::Offline>
                <p class="rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-950">
                    "Perangkat sedang offline. Sinkronkan transaksi dan muat ulang untuk memperbarui perkembangan."
                </p>
            </Show>

            <journey_plan::JourneyPlanPanel workspace=workspace refresh_operations=refresh_operations />
            <nav aria-label="Bagian Naik Kelas" class="flex flex-wrap gap-2 text-sm">
                <a class=BUTTON href="#growth-baseline">"Baseline usaha"</a>
                <a class=BUTTON href="#growth-outcome-goals">"Target laba dan retensi"</a>
                <a class=BUTTON href="#growth-operations">"Target outlet, stok, dan tim"</a>
                <a class=BUTTON href="#growth-level">"Level bisnis"</a>
                <a class=BUTTON href="#growth-financial-goals">"Target margin dan kas"</a>
                <a class=BUTTON href="#growth-missions">"Misi usaha"</a>
            </nav>
            <business::GrowthBusinessPanel />
            <operations::OperationsPanel refresh=refresh_operations />
            <GrowthScorePanel customer_only=false />
            {move || workspace.data.get().map(|data| view! {
                <GrowthOverview workspace=workspace data=data.clone() />
                <div class="grid items-start gap-4 lg:grid-cols-2">
                    <section class="rounded-xl border border-slate-200 bg-white p-4" aria-labelledby="growth-targets-title">
                        <h2 id="growth-targets-title" class="text-lg font-bold">"Target omzet aktif"</h2>
                        {data.targets.is_empty().then(|| view! {
                            <p class="mt-2 text-sm text-slate-600">"Belum ada target. Mulai dengan omzet bersih tunai untuk periode pilihanmu."</p>
                        })}
                        <ul class="mt-2 divide-y divide-slate-200">
                            {data.targets.into_iter().map(|target| view! {
                                <GrowthTargetCard workspace=workspace target=target />
                            }).collect_view()}
                        </ul>
                    </section>
                    <GrowthTargetForm workspace=workspace first_day=format!("{}-01", &data.period_end[..7]) />
                </div>
            })}
            <progression::GrowthProgressionPanel />
        </section>
    }
}

#[component]
fn GrowthOverview(workspace: GrowthWorkspace, data: GrowthProfile) -> impl IntoView {
    let report_period = format!("{} sampai {} WIB", data.period_start, data.period_end);
    view! {
        <div class="grid gap-4 md:grid-cols-2">
            <section class="rounded-xl border border-slate-200 bg-white p-4" aria-label="Omzet bersih dari kasir">
                <h2 class="text-sm font-bold">"Omzet bersih tunai"</h2>
                <p data-testid="growth-net-sales" class="mt-1 text-xl font-extrabold tabular-nums">
                    {data.net_sales_idr.map(|amount| MoneyIdr(amount).format_idr()).unwrap_or_else(|| "Belum ada data".into())}
                </p>
                <p class="mt-1 text-xs text-slate-600">{report_period}</p>
                <p class="mt-1 text-sm text-slate-700">
                    {format!("{} transaksi pada {} hari", data.confirmed_sales, data.confirmed_sale_days)}
                </p>
                <p class="mt-1 text-xs text-slate-600">"Berdasarkan penjualan terkonfirmasi, setelah retur dan di luar pajak."</p>
                {data.last_sale_day.map(|day| view! {
                    <p class="mt-1 text-xs text-slate-600">{format!("Hari penjualan terakhir: {day} WIB")}</p>
                })}
            </section>
            <section class="rounded-xl border border-slate-200 bg-white p-4" aria-label="Misi penjualan pertama">
                <h2 class="text-sm font-bold">"Penjualan nyata pertama"</h2>
                {match data.first_sale {
                    Some(award) => view! {
                        <p data-testid="growth-first-sale" class="mt-2 font-bold text-emerald-900">"First Sale · Terverifikasi"</p>
                        <p class="mt-1 text-xs text-slate-600">{format!("{} XP · {} · aturan v{}",
                            award.xp, format_wib_timestamp(&award.earned_at), award.rule_version)}</p>
                        <p class="mt-2 text-sm">"Tahap awal: Starter."</p>
                    }.into_any(),
                    None => view! {
                        <p class="mt-2 text-sm text-slate-700">"Tambahkan produk, selesaikan penjualan tunai untuk pelanggan, lalu sinkronkan transaksi."</p>
                        <div class="mt-2 flex flex-wrap gap-2">
                            <button type="button" class=BUTTON on:click=move |_| workspace.app.active_tab.set(ActiveTab::Catalog)>
                                "Tambah produk"
                            </button>
                            <button type="button" class=BUTTON on:click=move |_| workspace.app.active_tab.set(ActiveTab::Sell)>
                                "Buka kasir"
                            </button>
                        </div>
                    }.into_any(),
                }}
            </section>
        </div>
    }
}

#[component]
fn GrowthTargetCard(workspace: GrowthWorkspace, target: GrowthTarget) -> impl IntoView {
    let id = target.id;
    let baseline = target
        .baseline_idr
        .map(|amount| MoneyIdr(amount).format_idr())
        .unwrap_or_else(|| "Belum ada data pembanding".into());
    let progress = target
        .progress_idr
        .map(|amount| MoneyIdr(amount).format_idr())
        .unwrap_or_else(|| "Belum ada data penjualan".into());
    let goal = MoneyIdr(target.target_idr).format_idr();
    let reached = target
        .progress_idr
        .is_some_and(|amount| amount >= target.target_idr);

    view! {
        <li class="space-y-2 py-3" data-testid="growth-target">
            <div class="flex flex-wrap justify-between gap-2">
                <h3 class="font-bold">{target.label}</h3>
                <span class="text-sm font-semibold tabular-nums">{goal}</span>
            </div>
            <dl class="text-sm text-slate-700">
                <dt class="sr-only">"Periode target"</dt>
                <dd>{format!("{} sampai {} WIB", target.starts_on, target.due_on)}</dd>
                <dt class="font-semibold">"Omzet terkonfirmasi"</dt>
                <dd class="tabular-nums">{progress}
                    {reached.then(|| view! { <span class="ml-2 font-bold text-emerald-900">"Target tercapai"</span> })}
                </dd>
                <dt class="mt-1 text-xs">{format!("Pembanding {} sampai {}", target.baseline_start, target.baseline_end)}</dt>
                <dd class="text-xs tabular-nums">{baseline}</dd>
            </dl>
            <button type="button" class=BUTTON disabled=move || workspace.unavailable()
                on:click=move |_| workspace.archive(id.clone())>"Arsipkan target"</button>
        </li>
    }
}

#[component]
fn GrowthTargetForm(workspace: GrowthWorkspace, first_day: String) -> impl IntoView {
    let label = RwSignal::new(String::new());
    let amount = RwSignal::new(String::new());
    let start = RwSignal::new(first_day);
    let due = RwSignal::new(String::new());
    let key = RwSignal::new(new_uuid_v7());

    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        let Some(auth) = workspace.app.auth.get_untracked() else {
            return;
        };
        if workspace.unavailable() || !browser_is_online() {
            return;
        }
        let mut request = CreateGrowthTarget {
            idempotency_key: key.get_untracked(),
            label: label.get_untracked(),
            target_idr: amount.get_untracked().parse().unwrap_or_default(),
            starts_on: start.get_untracked(),
            due_on: due.get_untracked(),
        };
        if let Err(error) = normalize_growth_target(&mut request) {
            workspace.status.set(Some((error.to_string(), true)));
            return;
        }
        workspace.pending.set(true);
        spawn_local(async move {
            match api::create_growth_target(&auth.token, &request).await {
                Ok(_) => {
                    label.set(String::new());
                    amount.set(String::new());
                    key.set(new_uuid_v7());
                    workspace
                        .status
                        .set(Some(("Target tersimpan.".into(), false)));
                    workspace.reload();
                }
                Err(error) => workspace.status.set(Some((error.display_message(), true))),
            }
            workspace.pending.set(false);
        });
    };
    let is_submitting = move || workspace.pending.get();

    view! {
        <form class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" on:submit=submit aria-labelledby="growth-form-title">
            <h2 id="growth-form-title" class="text-lg font-bold">"Tentukan target omzet"</h2>
            <label class="block text-sm font-semibold">"Nama target"
                <input class=FIELD required maxlength="80" prop:value=move || label.get()
                    disabled=is_submitting on:input=move |event| { label.set(event_target_value(&event)); key.set(new_uuid_v7()); } />
            </label>
            <label class="block text-sm font-semibold">"Omzet bersih tunai (Rp)"
                <input class=FIELD type="number" min="1" max="1000000000000" step="1" required
                    disabled=is_submitting prop:value=move || amount.get()
                    on:input=move |event| { amount.set(event_target_value(&event)); key.set(new_uuid_v7()); } />
            </label>
            <div class="grid gap-2 sm:grid-cols-2">
                <label class="block min-w-0 text-sm font-semibold">"Mulai (WIB)"
                    <input class=FIELD type="date" required prop:value=move || start.get()
                        disabled=is_submitting on:input=move |event| { start.set(event_target_value(&event)); key.set(new_uuid_v7()); } />
                </label>
                <label class="block min-w-0 text-sm font-semibold">"Batas waktu (WIB)"
                    <input class=FIELD type="date" required prop:value=move || due.get()
                        disabled=is_submitting on:input=move |event| { due.set(event_target_value(&event)); key.set(new_uuid_v7()); } />
                </label>
            </div>
            <button class=PRIMARY type="submit" disabled=move || workspace.unavailable()>"Simpan target"</button>
        </form>
    }
}
