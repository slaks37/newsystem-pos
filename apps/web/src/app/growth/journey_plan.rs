use leptos::prelude::*;
use newsystem_pos_domain::{normalize_growth_target, normalize_operation_goal};
use newsystem_pos_shared_types::{
    CreateGrowthTarget, CreateOperationGoal, MoneyIdr, OperationGoal, OperationMetric, Role,
    SectorCode,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen_futures::spawn_local;

use super::{browser_is_online, GrowthWorkspace, BUTTON, FIELD, PRIMARY};
use crate::api;

const KEY: &str = "newsystem.growth-plan.v1";

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct JourneyPlan {
    version: u8,
    id: String,
    sector: String,
    objective: String,
    current_revenue: i64,
    target_revenue: i64,
    current_outlets: i64,
    target_outlets: i64,
    #[serde(default)]
    confirmation: Option<Confirmation>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Confirmation {
    merchant_id: String,
    starts_on: String,
    due_on: String,
    revenue_saved: bool,
    expansion_saved: bool,
}

impl JourneyPlan {
    fn read() -> Option<Self> {
        let raw = storage()?.get_item(KEY).ok()??;
        let plan: Self = serde_json::from_str(&raw).ok()?;
        (plan.version == 1
            && plan.id.len() == 36
            && SectorCode::parse(&plan.sector).is_some()
            && (0..=1_000_000_000_000).contains(&plan.current_revenue)
            && (1..=1_000_000_000_000).contains(&plan.target_revenue)
            && (1..=20).contains(&plan.current_outlets)
            && (1..=20).contains(&plan.target_outlets))
        .then_some(plan)
    }

    fn store(&self) -> bool {
        let Some(storage) = storage() else {
            return false;
        };
        if !Self::read().is_some_and(|saved| saved.id == self.id) {
            return false;
        }
        serde_json::to_string(self).is_ok_and(|json| storage.set_item(KEY, &json).is_ok())
    }

    fn forget(&self) {
        if Self::read().is_some_and(|saved| saved.id == self.id) {
            if let Some(storage) = storage() {
                let _ = storage.remove_item(KEY);
            }
        }
    }

    fn expansion(&self) -> i64 {
        (self.target_outlets - self.current_outlets).max(0)
    }
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub(in crate::app) fn signup_sector() -> Option<SectorCode> {
    let plan = JourneyPlan::read()?;
    SectorCode::parse(&plan.sector)
}

#[component]
pub(super) fn JourneyPlanPanel(
    workspace: GrowthWorkspace,
    refresh_operations: RwSignal<u32>,
) -> impl IntoView {
    let Some(plan) = JourneyPlan::read() else {
        return ().into_any();
    };
    let Some(auth) = workspace.app.auth.get_untracked() else {
        return ().into_any();
    };
    if auth.role != Role::Owner {
        return ().into_any();
    }
    let open = RwSignal::new(true);
    let active = RwSignal::new(plan.clone());
    let status = RwSignal::new(String::new());
    let starts = RwSignal::new(
        plan.confirmation
            .as_ref()
            .map(|c| c.starts_on.clone())
            .unwrap_or_else(crate::app::expenses::today_wib),
    );
    let due = RwSignal::new(
        plan.confirmation
            .as_ref()
            .map(|c| c.due_on.clone())
            .unwrap_or_default(),
    );
    let expansion_available = plan.expansion() > 0;
    let include_expansion = RwSignal::new(expansion_available);
    let wrong_workspace = plan
        .confirmation
        .as_ref()
        .is_some_and(|c| c.merchant_id != auth.merchant_id);
    let locked = move || active.with(|p| p.confirmation.is_some());
    let progress = format!(
        "Omzet {} → {} per bulan. Outlet {} → {}.",
        MoneyIdr(plan.current_revenue).format_idr(),
        MoneyIdr(plan.target_revenue).format_idr(),
        plan.current_outlets,
        plan.target_outlets
    );
    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        if wrong_workspace || workspace.unavailable() || !browser_is_online() {
            return;
        }
        let Some(auth) = workspace.app.auth.get_untracked() else {
            return;
        };
        if auth.role != Role::Owner {
            return;
        }
        let mut plan = active.get_untracked();
        let confirmation = plan.confirmation.clone().unwrap_or_else(|| Confirmation {
            merchant_id: auth.merchant_id.clone(),
            starts_on: starts.get_untracked(),
            due_on: due.get_untracked(),
            revenue_saved: false,
            expansion_saved: false,
        });
        if confirmation.merchant_id != auth.merchant_id {
            return;
        }
        let expansion = plan.expansion();
        let save_expansion = expansion > 0 && include_expansion.get_untracked();
        let mut revenue = CreateGrowthTarget {
            idempotency_key: plan.id.clone(),
            label: "Target omzet dari simulasi".into(),
            target_idr: plan.target_revenue,
            starts_on: confirmation.starts_on.clone(),
            due_on: confirmation.due_on.clone(),
        };
        let mut outlet = CreateOperationGoal {
            idempotency_key: plan.id.clone(),
            label: "Target ekspansi dari simulasi".into(),
            metric: OperationMetric::OutletExpansion,
            target_value: expansion,
            starts_on: confirmation.starts_on.clone(),
            due_on: confirmation.due_on.clone(),
        };
        if let Err(error) = normalize_growth_target(&mut revenue) {
            status.set(error.to_string());
            return;
        }
        if save_expansion {
            if let Err(error) = normalize_operation_goal(&mut outlet) {
                status.set(error.to_string());
                return;
            }
        }
        plan.confirmation = Some(confirmation.clone());
        if !plan.store() {
            status.set(
                "Rencana di perangkat berubah. Muat ulang untuk membuka rencana terbaru.".into(),
            );
            return;
        }
        active.set(plan.clone());
        workspace.pending.set(true);
        status.set("Menyimpan target…".into());
        spawn_local(async move {
            let mut confirmation = confirmation;
            let result = async {
                if !confirmation.revenue_saved {
                    api::create_growth_target(&auth.token, &revenue).await?;
                    confirmation.revenue_saved = true;
                }
                if save_expansion && !confirmation.expansion_saved {
                    api::send_json::<CreateOperationGoal, OperationGoal>(
                        "POST",
                        super::operations::GOALS,
                        Some(&auth.token),
                        Some(&outlet),
                    )
                    .await?;
                    confirmation.expansion_saved = true;
                }
                Ok::<(), api::ApiError>(())
            }
            .await;
            let revenue_saved = confirmation.revenue_saved;
            let expansion_saved = confirmation.expansion_saved;
            plan.confirmation = Some(confirmation);
            if result.is_ok() {
                plan.forget();
                let _ = open.try_set(false);
                let message = if expansion_saved {
                    "Target omzet dan ekspansi tersimpan."
                } else {
                    "Target omzet tersimpan."
                };
                let _ = workspace.status.try_set(Some((message.into(), false)));
            } else {
                plan.store();
                let _ = active.try_set(plan);
                if let Err(error) = result {
                    let _ = status.try_set(error.display_message());
                }
            }
            if revenue_saved && workspace.loading.try_get_untracked().is_some() {
                workspace.reload();
            }
            if expansion_saved {
                let _ = refresh_operations.try_update(|revision| *revision += 1);
            }
            let _ = workspace.pending.try_set(false);
        });
    };

    view! {
        <Show when=move || open.get()>
            <section data-testid="journey-plan" class="space-y-3 rounded-xl border border-teal-200 bg-teal-50 p-4" aria-labelledby="journey-plan-title">
                <h2 id="journey-plan-title" class="text-lg font-bold">"Rencana dari simulasi"</h2>
                {if wrong_workspace {
                    view! { <p class="text-sm">"Rencana ini sedang disimpan di ruang usaha lain. Kamu bisa menutupnya atau masuk ke ruang usaha asal."</p> }.into_any()
                } else {
                    view! {
                        <p class="text-sm font-medium">{progress.clone()}</p>
                        <p class="text-sm text-slate-700">"Ini angka yang kamu masukkan di simulator. POS memakai transaksi yang sudah tercatat untuk menilai kemajuan target."</p>
                        <form class="space-y-3" on:submit=submit>
                            <div class="grid max-w-xl gap-2 sm:grid-cols-2">
                                <label class="text-sm font-semibold">"Mulai target (WIB)"
                                    <input class=FIELD type="date" required prop:value=move || starts.get()
                                      disabled=locked on:input=move |event| starts.set(event_target_value(&event)) />
                                </label>
                                <label class="text-sm font-semibold">"Batas target (WIB)"
                                    <input class=FIELD type="date" required prop:value=move || due.get()
                                      disabled=locked on:input=move |event| due.set(event_target_value(&event)) />
                                </label>
                            </div>
                            <Show when=move || expansion_available>
                                <label class="flex min-h-11 items-center gap-2 text-sm">
                                    <input type="checkbox" prop:checked=move || include_expansion.get()
                                      disabled=move || workspace.pending.get()
                                      on:change=move |event| include_expansion.set(event_target_checked(&event)) />
                                    "Sertakan target outlet tambahan"
                                </label>
                            </Show>
                            <button class=PRIMARY type="submit" disabled=move || workspace.unavailable()>
                                "Konfirmasi dan simpan target"
                            </button>
                        </form>
                    }.into_any()
                }}
                <p class="text-sm" role="status">{move || status.get()}</p>
                <button type="button" class=BUTTON disabled=move || workspace.pending.get() on:click=move |_| {
                    active.get_untracked().forget();
                    open.set(false);
                }>"Tutup rencana"</button>
            </section>
        </Show>
    }.into_any()
}
