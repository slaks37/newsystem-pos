use leptos::prelude::*;
use newsystem_pos_domain::normalize_outcome_goal;
use newsystem_pos_shared_types::{
    format_wib_timestamp, new_uuid_v7, CreateOutcomeGoal, GrowthTargetArchive, MoneyIdr,
    OutcomeGoal, OutcomeMeasurement, OutcomeMetric,
};

use super::{BusinessWorkspace, RetentionEvidence};
use crate::{
    api,
    app::{
        catalog_bulk::rupiah,
        growth::{parse_percent, percent, BUTTON, FIELD, PRIMARY},
    },
};

const GOALS: &str = "/api/v1/growth/outcome-goals";

fn value(metric: OutcomeMetric, measurement: i64) -> String {
    match metric {
        OutcomeMetric::OperatingProfit => MoneyIdr(measurement).format_idr(),
        OutcomeMetric::CustomerRetention => percent(measurement),
    }
}

#[component]
pub(super) fn OutcomeGoalsPanel(workspace: BusinessWorkspace) -> impl IntoView {
    view! {
        <section id="growth-outcome-goals" aria-labelledby="growth-outcome-title"
            class="scroll-mt-4 space-y-3 rounded-xl border border-slate-200 bg-white p-4">
            <h2 id="growth-outcome-title" class="text-lg font-bold">"Target laba dan retensi"</h2>
            <div class="grid gap-4 lg:grid-cols-2">
                <div class="min-w-0 space-y-2">
                    {move || workspace.data.get().map(|data| view! {
                        {data.goals.is_empty().then(||view! {
                            <p class="text-sm text-slate-600">"Belum ada target laba atau retensi."</p>
                        })}
                        <ul class="divide-y divide-slate-200">
                            {data.goals.into_iter().map(|goal| view! {<OutcomeCard workspace=workspace goal=goal />}).collect_view()}
                        </ul>
                        {(!data.archived_goals.is_empty()).then(||view! {
                            <details class="rounded-lg border border-slate-200 p-3" data-testid="growth-outcome-archive">
                                <summary class="cursor-pointer text-sm font-semibold">"Arsip laba dan retensi"</summary>
                                <ul class="divide-y divide-slate-200">
                                    {data.archived_goals.into_iter().map(|goal|view! {<OutcomeCard workspace=workspace goal=goal />}).collect_view()}
                                </ul>
                            </details>
                        })}
                    })}
                </div>
                <OutcomeForm workspace=workspace />
            </div>
        </section>
    }
}

#[component]
fn OutcomeCard(goal: OutcomeGoal, workspace: BusinessWorkspace) -> impl IntoView {
    let id = goal.id;
    let metric = goal.metric;
    let archived = goal.archived_at.is_some();
    let measured = goal.progress.as_ref().and_then(OutcomeMeasurement::value);
    let baseline = goal.baseline.as_ref().and_then(OutcomeMeasurement::value);
    let reached = measured.is_some_and(|actual| actual >= goal.target_value);
    view! {
        <li class="space-y-2 py-3" data-testid="growth-outcome-goal">
            <div class="flex flex-wrap justify-between gap-2">
                <div><h3 class="break-words font-semibold">{goal.label}</h3>
                    <p class="text-xs text-slate-600">{metric.label()}</p></div>
                <p class="text-sm font-semibold tabular-nums">{value(metric,goal.target_value)}</p>
            </div>
            <p class="text-xs text-slate-600">{format!("{} sampai {} WIB",goal.starts_on,goal.due_on)}</p>
            {(!archived).then(||view! {
                <dl class="space-y-1 text-sm">
                    <div><dt class="font-semibold">"Hasil tercatat"</dt>
                        <dd data-testid="outcome-goal-progress">{measured.map(|number|value(metric,number))
                            .unwrap_or_else(|| if goal.measured_through.is_none() {"Periode belum mulai".into()}else{"Belum cukup data".into()})}
                            {reached.then_some(" · Target tercapai")}
                        </dd></div>
                    <div><dt class="font-semibold">"Pembanding"</dt>
                        <dd>{baseline.map(|number|value(metric,number)).unwrap_or_else(||"Belum cukup data".into())}</dd>
                        <dd class="text-xs text-slate-600">{format!("{} sampai {} WIB",goal.baseline_start,goal.baseline_end)}</dd></div>
                </dl>
                {goal.progress.map(|progress|view! {
                    <details class="rounded border border-slate-200 p-2">
                        <summary class="cursor-pointer text-xs font-semibold">"Sumber dan kecukupan bukti"</summary>
                        <div class="mt-2">
                            {match progress {
                                OutcomeMeasurement::OperatingProfit(report) => view! {
                                    <p class="text-xs text-slate-700">
                                        {format!("{} dari {} penjualan punya HPP lengkap · {} catatan biaya aktif",report.sales_with_hpp,
                                            report.confirmed_sales,report.expense_records)}
                                    </p>
                                    <p class="text-xs text-slate-600">"Laba dihitung dari omzet bersih setelah retur dikurangi HPP dan biaya operasional tercatat."</p>
                                }.into_any(),
                                OutcomeMeasurement::CustomerRetention(report)=>view! {<RetentionEvidence report=report />}.into_any(),
                            }}
                        </div>
                    </details>
                })}
            })}
            {goal.achievement.and_then(|item|item.evidence.value().map(|amount|(item,amount)))
                .map(|(item,amount)|view! {
                    <p class="rounded bg-teal-50 p-2 text-xs text-teal-950" data-testid="growth-outcome-achievement">
                        {format!("Pencapaian tercatat {} · bukti hingga {} WIB · {}",
                            value(metric,amount),item.measured_through,format_wib_timestamp(&item.recorded_at))}
                    </p>
                })}
            {(!archived).then(||view! {
                <button type="button" class=BUTTON disabled=move ||workspace.unavailable()
                    on:click=move |_| {
                        let endpoint=format!("{GOALS}/{id}/archive");
                        workspace.run("Target laba atau retensi diarsipkan.", move |token| async move {
                            let _: GrowthTargetArchive=api::send_json::<(),_>("POST",&endpoint,Some(&token),None).await?;
                            Ok(())
                        });
                    }>"Arsipkan sasaran"</button>
            })}
        </li>
    }
}

#[component]
fn OutcomeForm(workspace: BusinessWorkspace) -> impl IntoView {
    let metric = RwSignal::new(OutcomeMetric::OperatingProfit);
    let label = RwSignal::new(String::new());
    let target = RwSignal::new(String::new());
    let start = RwSignal::new(String::new());
    let due = RwSignal::new(String::new());
    let key = RwSignal::new(new_uuid_v7());
    Effect::new(move |_| {
        let first = workspace.data.with(|data| {
            data.as_ref()?
                .today
                .get(..7)
                .map(|month| format!("{month}-01"))
        });
        if start.get_untracked().is_empty() {
            if let Some(value) = first {
                start.set(value);
            }
        }
    });
    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        let kind = metric.get_untracked();
        let raw = target.get_untracked();
        let mut command = CreateOutcomeGoal {
            idempotency_key: key.get_untracked(),
            label: label.get_untracked(),
            metric: kind,
            target_value: match kind {
                OutcomeMetric::OperatingProfit => rupiah(&raw),
                OutcomeMetric::CustomerRetention => parse_percent(&raw),
            }
            .unwrap_or_default(),
            starts_on: start.get_untracked(),
            due_on: due.get_untracked(),
        };
        if let Err(error) = normalize_outcome_goal(&mut command) {
            workspace.status.set(Some((error.to_string(), true)));
            return;
        }
        workspace.run(
            "Target laba atau retensi tersimpan.",
            move |token| async move {
                let _: OutcomeGoal =
                    api::send_json("POST", GOALS, Some(&token), Some(&command)).await?;
                let _ = label.try_set(String::new());
                let _ = target.try_set(String::new());
                let _ = key.try_set(new_uuid_v7());
                Ok(())
            },
        );
    };
    view! {
        <form class="space-y-3 rounded-lg border border-slate-200 p-3" on:submit=submit>
            <h3 class="font-semibold">"Buat sasaran laba atau retensi"</h3>
            <fieldset class="grid gap-3 text-sm" disabled=move || workspace.unavailable() ||workspace.data.with(Option::is_none)>
                <label class="grid gap-1">"Jenis sasaran"
                    <select class=FIELD prop:value=move ||metric.get().code() on:change=move |event| {
                        metric.set(if event_target_value(&event)=="customer_retention" {OutcomeMetric::CustomerRetention}
                            else {OutcomeMetric::OperatingProfit});
                        target.set(String::new());
                        key.set(new_uuid_v7());
                    }>
                        <option value="operating_profit">"Laba operasional"</option>
                        <option value="customer_retention">"Retensi pelanggan"</option>
                    </select>
                </label>
                <label class="grid gap-1">"Nama sasaran"
                    <input class=FIELD required maxlength="80" prop:value=move ||label.get() on:input=move |event|{
                        label.set(event_target_value(&event));
                        key.set(new_uuid_v7());
                    } />
                </label>
                <label class="grid gap-1">
                    {move ||if metric.get()==OutcomeMetric::OperatingProfit {"Laba yang ingin dicapai (Rp)"}else{"Retensi yang ingin dicapai (%)"}}
                    <input class=FIELD required maxlength="20" inputmode="decimal" prop:value=move ||target.get() on:input=move |event|{
                        target.set(event_target_value(&event));
                        key.set(new_uuid_v7());
                    } />
                </label>
                <div class="grid gap-2 sm:grid-cols-2">
                    <label class="grid min-w-0 gap-1">"Mulai sasaran"
                        <input class=FIELD type="date" required prop:value=move ||start.get() on:input=move |event|{
                            start.set(event_target_value(&event));
                            key.set(new_uuid_v7());
                        } />
                    </label>
                    <label class="grid min-w-0 gap-1">"Tenggat sasaran"
                        <input class=FIELD type="date" required prop:value=move ||due.get() on:input=move |event|{
                            due.set(event_target_value(&event));
                            key.set(new_uuid_v7());
                        } />
                    </label>
                </div>
                <p class="text-xs text-slate-600">{move ||if metric.get()==OutcomeMetric::OperatingProfit {
                    "Penilaian memakai penjualan terkonfirmasi, HPP lengkap, dan biaya operasional tercatat."
                }else{
                    "Retensi mengukur pelanggan periode pembanding yang kembali membeli pada periode sasaran."
                }}</p>
                <button type="submit" class=PRIMARY>"Simpan sasaran"</button>
            </fieldset>
        </form>
    }
}
