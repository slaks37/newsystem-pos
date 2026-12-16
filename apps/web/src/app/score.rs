use leptos::prelude::*;
use newsystem_pos_shared_types::{
    format_wib_timestamp, GrowthScoreProfile, MoneyIdr, ScoreComponent, ScoreDimension,
    ScoreEvidence,
};
use wasm_bindgen_futures::spawn_local;

use super::{browser_is_online, AppState};
use crate::api;

const BUTTON: &str = "min-h-11 rounded-lg border border-slate-300 bg-white px-3 text-sm font-semibold disabled:opacity-60";

fn caption(dimension: ScoreDimension, evidence: &ScoreEvidence) -> String {
    match dimension {
        ScoreDimension::FinancialHealth => format!(
            "{} dengan HPP lengkap dari {} penjualan · {} catatan biaya",
            evidence.costed_sales, evidence.sales_count, evidence.posted_expenses
        ),
        ScoreDimension::SalesGrowth => format!(
            "Omzet {} · pembanding {}",
            evidence
                .net_sales_idr
                .map(|value| MoneyIdr(value).format_idr())
                .unwrap_or("belum tercatat".into()),
            evidence
                .baseline_sales_idr
                .map(|value| MoneyIdr(value).format_idr())
                .unwrap_or("belum tercatat".into()),
        ),
        ScoreDimension::Operations => format!(
            "{} dari {} baris cocok sebelum koreksi",
            evidence.matching_stocktake_lines, evidence.stocktake_lines
        ),
        ScoreDimension::Governance => format!(
            "{} dari {} transaksi lolos pemeriksaan",
            evidence.reconciled_sales, evidence.recorded_sales
        ),
        ScoreDimension::CustomerGrowth => format!(
            "{} pembelian berulang dari {} pelanggan teridentifikasi",
            evidence.repeat_customers, evidence.identified_customers
        ),
        ScoreDimension::Learning => format!(
            "{} kuis lulus dari {} hasil tercatat",
            evidence.academy_passes, evidence.academy_quizzes
        ),
    }
}

#[component]
fn DimensionTile(component: ScoreComponent, caption: String) -> impl IntoView {
    let (name, _, _) = component.dimension.labels();
    let label = component
        .score
        .map(|value| format!("{value}/100"))
        .unwrap_or_else(|| "Data belum cukup".into());
    view! {
        <article class="min-w-0 rounded-lg border border-slate-200 p-3">
            <header class="flex flex-wrap items-baseline justify-between gap-2">
                <h3 class="text-sm font-semibold">{name}</h3>
                <strong class="text-sm text-teal-900">{label}</strong>
            </header>
            {component.score.map(|value|view! {
                <meter aria-label=name min=0 max=100 value=value class="my-1 h-2.5 w-full"></meter>
            })}
            <p class="mt-1 text-xs font-medium text-slate-700">{caption}</p>
            <p class="mt-1 text-xs text-slate-600">{component.reason} {format!("· Bobot {}%",component.weight_pct)}</p>
            {component.action.map(|action|view! {
                <p class="mt-2 text-sm text-slate-800">{action}</p>
            })}
        </article>
    }
}

#[component]
pub(super) fn GrowthScorePanel(customer_only: bool) -> impl IntoView {
    let state = expect_context::<AppState>();
    let profile = RwSignal::new(None::<GrowthScoreProfile>);
    let loading = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    let fetch_score = move |save: bool| {
        if loading.get_untracked() {
            return;
        }
        let Some(auth) = state.auth.get_untracked() else {
            return;
        };
        if !browser_is_online() {
            status.set("Sambungkan perangkat untuk memuat Growth Score.".into());
            return;
        }
        loading.set(true);
        spawn_local(async move {
            let (method, path) = if save {
                ("POST", "/api/v1/growth/score/snapshot")
            } else {
                ("GET", "/api/v1/growth/score")
            };
            match api::send_json::<(), GrowthScoreProfile>(method, path, Some(&auth.token), None)
                .await
            {
                Ok(result) => {
                    let _ = profile.try_set(Some(result));
                    let _ = status.try_set(if save {
                        "Rekam skor periode ini tersimpan.".into()
                    } else {
                        String::new()
                    });
                }
                Err(error) => {
                    let _ = status.try_set(error.display_message());
                }
            }
            let _ = loading.try_set(false);
        });
    };
    Effect::new(move |_| fetch_score(false));
    view! {
        <section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4"
            aria-label=if customer_only {"Indikator pertumbuhan pelanggan"}else{"Growth Score"}>
            <header class="flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 class="text-lg font-bold">{if customer_only {"Pertumbuhan pelanggan"}else{"Growth Score"}}</h2>
                    <p class="text-sm text-slate-600">"Indikator usaha dari catatan terkonfirmasi seluruh outlet."</p>
                </div>
                <button type="button" class=BUTTON disabled=move || loading.get()
                    on:click=move |_| fetch_score(!customer_only)>
                    {if customer_only {"Muat ulang indikator"}else{"Hitung dan simpan snapshot"}}
                </button>
            </header>
            <p role="status" class="text-sm text-slate-700">
                {move || if loading.get() {"Memuat indikator…".into()}else{status.get()}}
            </p>
            {move || profile.get().map(|data| {
                let report=data.report;
                let evidence=report.evidence;
                let overall=report.score.map(|value|format!("{value}/100"))
                    .unwrap_or_else(||"Belum cukup data untuk menilai kesehatan bisnismu.".into());
                let period=format!("{} sampai {} WIB · metode v{}",evidence.period_start,evidence.period_end,report.rule_version);
                let evidence_for_tiles=evidence.clone();
                view! {
                    <p class="text-xs text-slate-600">
                        {period} {format!("· dihitung {}",format_wib_timestamp(&report.assessed_at))}
                    </p>
                    {customer_only.then(||view! {
                        <p class="text-sm text-slate-700">{format!(
                            "{} anggota dari {} kontak · {} penjualan terkait pelanggan",
                            evidence.members,evidence.crm_contacts,evidence.customer_sales
                        )}</p>
                    })}
                    {(!customer_only).then(||view! {
                        <div class="rounded-lg bg-teal-50 p-3">
                            <p data-testid="growth-score-value" class="text-xl font-bold text-teal-950">{overall}</p>
                            <p class="text-sm text-slate-700">
                                {format!("Cakupan data {}% · minimum {}%",report.coverage_pct,report.required_coverage_pct)}
                            </p>
                            <p class="text-xs text-slate-600">{evidence.latest_confirmed_sale.as_deref().map(|at|
                                format!("Penjualan terkonfirmasi terakhir {}",format_wib_timestamp(at)))
                                .unwrap_or_else(||"Belum ada penjualan terkonfirmasi pada periode ini.".into())}</p>
                            <a class="min-h-11 inline-flex items-center text-sm text-teal-800 underline" href="/growth/score">
                                "Baca metode Growth Score"
                            </a>
                        </div>
                    })}
                    <div class="grid gap-2 md:grid-cols-2">
                        {report.components.into_iter()
                            .filter(|component|!customer_only || component.dimension==ScoreDimension::CustomerGrowth)
                            .map(|component| {
                                let details=caption(component.dimension,&evidence_for_tiles);
                                view! { <DimensionTile component=component caption=details /> }
                            }).collect_view()}
                    </div>
                    {(!customer_only && !report.changes.is_empty()).then(||view! {
                        <div>
                            <h3 class="font-semibold">"Perubahan sejak snapshot terakhir"</h3>
                            <ul class="list-disc pl-5 text-sm">
                                {report.changes.into_iter().map(|reason|view! {<li>{reason}</li>}).collect_view()}
                            </ul>
                        </div>
                    })}
                    {(!customer_only && !data.history.is_empty()).then(||view! {
                        <details class="rounded-lg border border-slate-200 p-3">
                            <summary class="cursor-pointer text-sm font-semibold">"Riwayat snapshot"</summary>
                            <ul class="divide-y">
                                {data.history.into_iter().map(|point|view! {
                                    <li class="py-2 text-sm">{format!("{} · {} · cakupan {}% · v{}",point.period_end,
                                        point.score.map(|value|format!("{value}/100")).unwrap_or_else(||"Data belum cukup".into()),
                                        point.coverage_pct,point.rule_version)}</li>
                                }).collect_view()}
                            </ul>
                        </details>
                    })}
                }
            })}
        </section>
    }
}
