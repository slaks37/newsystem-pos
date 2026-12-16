mod condition;
mod goals;

use std::future::Future;

use leptos::prelude::*;
use newsystem_pos_shared_types::{CustomerRetention, GrowthBusinessWorkspace, SyncOperatingMode};
use wasm_bindgen_futures::spawn_local;

use super::{browser_is_online, percent, AppState, BUTTON};
use crate::api;

const VERIFY: &str = "/api/v1/growth/business/verify";

#[derive(Clone, Copy)]
struct BusinessWorkspace {
    app: AppState,
    data: RwSignal<Option<GrowthBusinessWorkspace>>,
    busy: RwSignal<bool>,
    status: RwSignal<Option<(String, bool)>>,
}

impl BusinessWorkspace {
    fn unavailable(self) -> bool {
        self.busy.get() || self.app.sync_mode.get() == SyncOperatingMode::Offline
    }

    fn run<Fut>(self, message: &'static str, action: impl FnOnce(String) -> Fut + 'static)
    where
        Fut: Future<Output = Result<(), api::ApiError>> + 'static,
    {
        if self.busy.get_untracked() {
            return;
        }
        if !browser_is_online() {
            self.status.set(Some((
                "Sambungkan perangkat untuk memverifikasi catatan usaha.".into(),
                true,
            )));
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        self.status.set(None);
        self.busy.set(true);
        spawn_local(async move {
            let result = async {
                action(auth.token.clone()).await?;
                let data = api::send_json::<(), GrowthBusinessWorkspace>(
                    "POST",
                    VERIFY,
                    Some(&auth.token),
                    None,
                )
                .await?;
                let _ = self.data.try_set(Some(data));
                Ok::<_, api::ApiError>(())
            }
            .await;
            let status = match result {
                Ok(()) => (!message.is_empty()).then(|| (message.into(), false)),
                Err(error) => Some((error.display_message(), true)),
            };
            let _ = self.status.try_set(status);
            let _ = self.busy.try_set(false);
        });
    }
}

#[component]
pub(in crate::app) fn GrowthBusinessPanel() -> impl IntoView {
    let workspace = BusinessWorkspace {
        app: expect_context::<AppState>(),
        data: RwSignal::new(None),
        busy: RwSignal::new(false),
        status: RwSignal::new(None),
    };
    Effect::new(move |_| workspace.run("", |_| async { Ok(()) }));
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <p class=move || if workspace.status.with(|item|item.as_ref().is_some_and(|(_, failed)|*failed)) {
                    "text-sm text-rose-800"
                }else{"text-sm text-slate-700"} role="status" data-testid="growth-business-status">
                    {move || if workspace.busy.get() {
                        "Memuat kondisi usaha…".into()
                    } else {
                        workspace.status.get().map(|(message,_)|message).unwrap_or_default()
                    }}
                </p>
                <button type="button" class=BUTTON disabled=move || workspace.unavailable()
                    on:click=move |_| workspace.run("Kondisi usaha diperbarui.", |_| async {Ok(())})>
                    "Perbarui kondisi dan target"
                </button>
            </div>
            <condition::BaselinePanel workspace=workspace />
            <goals::OutcomeGoalsPanel workspace=workspace />
        </div>
    }
}

#[component]
fn RetentionEvidence(report: CustomerRetention) -> impl IntoView {
    let value = report
        .retention_bps
        .map(percent)
        .unwrap_or_else(|| "Belum cukup data".into());
    view! {
        <div class="space-y-1" data-testid="customer-retention-evidence">
            <p class="font-semibold text-teal-950" data-testid="customer-retention-value">{value}</p>
            <p class="text-sm text-slate-700">{format!("{} dari {} pelanggan periode pembanding kembali membeli",
                report.returning_customers,report.cohort_customers)}</p>
            <p class="text-xs text-slate-600">{format!("Pembanding {} sampai {} WIB · {} dari {} penjualan terhubung",
                report.cohort_start,report.cohort_end,report.cohort_linked_sales,report.cohort_sales)}</p>
            <p class="text-xs text-slate-600">{format!("Pengamatan {} sampai {} WIB · {} dari {} penjualan terhubung",
                report.followup_start,report.followup_end,report.followup_linked_sales,report.followup_sales)}</p>
            {report.retention_bps.is_none().then(|| view! {
                <p class="text-xs text-slate-700">{format!("Perlu {} pelanggan pada pembanding dan minimal {} penjualan terhubung di tiap periode.",
                    report.minimum_cohort,percent(report.minimum_link_bps as i64))}</p>
            })}
        </div>
    }
}

#[component]
pub(in crate::app) fn CustomerRetentionPanel() -> impl IntoView {
    let app = expect_context::<AppState>();
    let retention = RwSignal::new(None::<CustomerRetention>);
    let status = RwSignal::new(String::new());
    let loading = RwSignal::new(false);
    let reload = move |_| {
        if loading.get_untracked() {
            return;
        }
        if !browser_is_online() {
            status.set("Sambungkan perangkat untuk memuat retensi.".into());
            return;
        }
        let Some(auth) = app.auth.get_untracked() else {
            return;
        };
        loading.set(true);
        status.set("Memuat bukti retensi…".into());
        spawn_local(async move {
            match api::send_json::<(), CustomerRetention>(
                "GET",
                "/api/v1/growth/customer-retention",
                Some(&auth.token),
                None,
            )
            .await
            {
                Ok(report) => {
                    let _ = retention.try_set(Some(report));
                    let _ = status.try_set(String::new());
                }
                Err(error) => {
                    let _ = status.try_set(error.display_message());
                }
            }
            let _ = loading.try_set(false);
        });
    };
    Effect::new(move |_| reload(()));
    view! {
        <section class="space-y-2 rounded-xl border border-slate-200 bg-white p-4" aria-labelledby="crm-retention-title">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <h2 id="crm-retention-title" class="text-lg font-bold">"Retensi pelanggan"</h2>
                <button type="button" class=BUTTON on:click=move |_|reload(()) disabled=move ||loading.get()>
                    "Muat ulang retensi"
                </button>
            </div>
            <p class="text-sm text-slate-600" role="status">{move ||status.get()}</p>
            {move || retention.get().map(|report|view! {<RetentionEvidence report=report />})}
            <a href="/app/growth#growth-outcome-goals" class="inline-flex min-h-11 items-center text-sm text-teal-800 underline">
                "Buka target retensi di Naik Kelas"
            </a>
        </section>
    }
}
