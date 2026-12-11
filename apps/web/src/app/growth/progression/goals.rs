use karsa_domain::normalize_financial_goal;
use karsa_shared_types::{
    format_wib_timestamp, new_uuid_v7, CreateFinancialGoal, FinancialGoal, FinancialGoalMetric,
    GrowthTargetArchive, MoneyIdr,
};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

use super::{ProgressWorkspace, BUTTON};
use crate::{
    api,
    app::{
        catalog_bulk::rupiah,
        growth::{FIELD, PRIMARY},
    },
};

const GOALS: &str = "/api/v1/growth/financial-goals";

pub(super) fn percent(bps: i64) -> String {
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

fn metric_value(metric: FinancialGoalMetric, value: i64) -> String {
    match metric {
        FinancialGoalMetric::GrossMargin => percent(value),
        FinancialGoalMetric::CashReserve => MoneyIdr(value).format_idr(),
    }
}

#[component]
pub(super) fn FinancialGoalsPanel(workspace: ProgressWorkspace) -> impl IntoView {
    view! {
        <section class="scroll-mt-4 space-y-3 rounded-xl border border-slate-200 bg-white p-4"
            id="growth-financial-goals" aria-labelledby="growth-financial-goals-title">
            <div>
                <h2 id="growth-financial-goals-title" class="text-lg font-bold">"Target margin dan kas"</h2>
                <p class="text-sm text-slate-600">"Bandingkan targetmu dengan hasil penjualan dan saldo kas yang tercatat di POS."</p>
            </div>
            <div class="grid items-start gap-4 lg:grid-cols-2">
                <div>
                    <h3 class="font-semibold">"Target keuangan aktif"</h3>
                    {move || workspace.data.get().map(|data| view! {
                        {data.financial_goals.is_empty().then(||view! {
                            <p class="mt-2 text-sm text-slate-600">"Belum ada target margin atau kas."</p>
                        })}
                        <ul class="divide-y divide-slate-200">
                            {data.financial_goals.into_iter().map(|goal|view! {
                                <GoalCard workspace=workspace goal=goal today=data.today.clone() />
                            }).collect_view()}
                        </ul>
                        {(!data.archived_financial_goals.is_empty()).then(||view! {
                            <details class="mt-3 rounded-lg border border-slate-200 p-3" data-testid="growth-financial-archive">
                                <summary class="cursor-pointer font-semibold">"Arsip target keuangan"</summary>
                                <ul class="divide-y divide-slate-200">
                                    {data.archived_financial_goals.into_iter().map(|goal|view! {
                                        <GoalCard workspace=workspace goal=goal today=data.today.clone() />
                                    }).collect_view()}
                                </ul>
                            </details>
                        })}
                    })}
                </div>
                <GoalForm workspace=workspace />
            </div>
        </section>
    }
}

#[component]
fn GoalCard(workspace: ProgressWorkspace, goal: FinancialGoal, today: String) -> impl IntoView {
    let id = goal.id;
    let metric = goal.metric;
    let archived = goal.archived_at.is_some();
    let goal_value = metric_value(metric, goal.target_value);
    let scheduled = goal.starts_on > today;
    let expired = goal.due_on < today;
    let reached = goal
        .progress
        .value
        .is_some_and(|value| value >= goal.target_value);
    let progress = goal
        .progress
        .value
        .map(|value| metric_value(metric, value))
        .unwrap_or_else(|| {
            if scheduled {
                "Periode belum mulai".into()
            } else {
                "Belum cukup data".into()
            }
        });
    let caption = match metric {
        FinancialGoalMetric::GrossMargin => format!(
            "{} dari {} penjualan memiliki HPP lengkap",
            goal.progress.verified_records, goal.progress.total_records
        ),
        FinancialGoalMetric::CashReserve => format!(
            "{} baris jurnal kas dan bank tercatat",
            goal.progress.verified_records
        ),
    };
    let baseline = goal
        .baseline
        .value
        .map(|value| metric_value(metric, value))
        .unwrap_or_else(|| "Belum cukup data".into());
    let baseline_range = if metric == FinancialGoalMetric::CashReserve {
        format!("Saldo hingga {} WIB", goal.baseline_end)
    } else {
        format!(
            "Periode {} sampai {} WIB",
            goal.baseline_start, goal.baseline_end
        )
    };
    view! {
        <li class="space-y-2 py-3" data-testid="growth-financial-goal">
            <div class="flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h4 class="font-semibold break-words">{goal.label}</h4>
                    <p class="text-xs text-slate-600">{metric.label()}</p>
                </div>
                <p class="text-sm font-semibold tabular-nums">{goal_value}</p>
            </div>
            <p class="text-xs text-slate-600">{format!("{} sampai {} WIB",goal.starts_on,goal.due_on)}
                {(expired && !archived).then_some(" · Periode selesai")}
            </p>
            {(!archived).then(||view! {
                <dl class="text-sm text-slate-700">
                    <dt class="font-semibold">"Hasil tercatat"</dt>
                    <dd class="tabular-nums">{progress} {reached.then_some(" · Target tercapai")}</dd>
                    <dd class="text-xs text-slate-600">{caption}</dd>
                    <dt class="mt-1 font-semibold">"Pembanding"</dt>
                    <dd class="text-xs text-slate-700">{baseline} " · " {baseline_range}</dd>
                </dl>
            })}
            {goal.completion.map(|completion|view! {
                <p class="rounded bg-teal-50 px-2 py-1 text-xs text-teal-950">
                    {format!("Pencapaian tercatat {} dari bukti hingga {} WIB · {}",
                        metric_value(metric,completion.measured_value),completion.measured_through,format_wib_timestamp(&completion.recorded_at))}
                </p>
            })}
            {(!archived).then(||view! {
                <button type="button" class=BUTTON disabled=move || workspace.unavailable()
                    on:click=move |_| {
                        let Some(token)=workspace.start() else { return };
                        let path=format!("{GOALS}/{id}/archive");
                        spawn_local(async move {
                            let result=match api::send_json::<(),GrowthTargetArchive>("POST",&path,Some(&token),None).await {
                                Ok(_) => workspace.load(&token).await,
                                Err(error) => Err(error),
                            };
                            workspace.finish(result,"Target keuangan diarsipkan.");
                        });
                    }>"Arsipkan target keuangan"</button>
            })}
        </li>
    }
}

#[component]
fn GoalForm(workspace: ProgressWorkspace) -> impl IntoView {
    let metric = RwSignal::new(FinancialGoalMetric::GrossMargin);
    let title = RwSignal::new(String::new());
    let value = RwSignal::new(String::new());
    let from = RwSignal::new(String::new());
    let through = RwSignal::new(String::new());
    let key = RwSignal::new(new_uuid_v7());
    Effect::new(move |_| {
        let first_day = workspace.data.with(|data| {
            data.as_ref()?
                .today
                .get(..7)
                .map(|month| format!("{month}-01"))
        });
        if let Some(first_day) = first_day {
            if from.get_untracked().is_empty() {
                from.set(first_day);
            }
        }
    });
    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        let metric = metric.get_untracked();
        let raw = value.get_untracked();
        let parsed = match metric {
            FinancialGoalMetric::GrossMargin => parse_percent(&raw),
            FinancialGoalMetric::CashReserve => rupiah(&raw),
        };
        let mut input = CreateFinancialGoal {
            idempotency_key: key.get_untracked(),
            label: title.get_untracked(),
            metric,
            target_value: parsed.unwrap_or_default(),
            starts_on: from.get_untracked(),
            due_on: through.get_untracked(),
        };
        if let Err(error) = normalize_financial_goal(&mut input) {
            workspace.status.set(Some((error.to_string(), true)));
            return;
        }
        let Some(token) = workspace.start() else {
            return;
        };
        spawn_local(async move {
            let result =
                match api::send_json::<_, FinancialGoal>("POST", GOALS, Some(&token), Some(&input))
                    .await
                {
                    Ok(_) => {
                        let _ = title.try_set(String::new());
                        let _ = value.try_set(String::new());
                        let _ = key.try_set(new_uuid_v7());
                        workspace.load(&token).await
                    }
                    Err(error) => Err(error),
                };
            workspace.finish(result, "Target keuangan tersimpan.");
        });
    };
    view! {
        <form class="space-y-3 rounded-lg border border-slate-200 p-3" on:submit=submit>
            <h3 class="font-semibold">"Tambah target keuangan"</h3>
            <fieldset class="grid gap-3 text-sm" disabled=move || workspace.unavailable() || workspace.data.with(Option::is_none)>
                <label class="grid gap-1">"Jenis target"
                    <select class=FIELD prop:value=move ||metric.get().code() on:change=move |event| {
                        let selected=event_target_value(&event);
                        metric.set(if selected=="cash_reserve" {FinancialGoalMetric::CashReserve}else{FinancialGoalMetric::GrossMargin});
                        value.set(String::new());
                        key.set(new_uuid_v7());
                    }>
                        <option value="gross_margin">"Margin kotor"</option>
                        <option value="cash_reserve">"Cadangan kas tercatat"</option>
                    </select>
                </label>
                <label class="grid gap-1">"Nama target keuangan"
                    <input class=FIELD required maxlength="80" prop:value=move ||title.get() on:input=move |event| {
                        title.set(event_target_value(&event));
                        key.set(new_uuid_v7());
                    } />
                </label>
                <label class="grid gap-1">
                    {move ||if metric.get()==FinancialGoalMetric::GrossMargin {"Margin target (%)"}else{"Saldo target (Rp)"}}
                    <input class=FIELD required maxlength="20" inputmode="decimal" prop:value=move ||value.get()
                        on:input=move |event| {
                            value.set(event_target_value(&event));
                            key.set(new_uuid_v7());
                        } />
                </label>
                <div class="grid gap-2 sm:grid-cols-2">
                    <label class="grid min-w-0 gap-1">"Mulai target keuangan"
                        <input type="date" class=FIELD required prop:value=move ||from.get() on:input=move |event| {
                            from.set(event_target_value(&event));
                            key.set(new_uuid_v7());
                        } />
                    </label>
                    <label class="grid min-w-0 gap-1">"Batas target keuangan"
                        <input type="date" class=FIELD required prop:value=move ||through.get() on:input=move |event| {
                            through.set(event_target_value(&event));
                            key.set(new_uuid_v7());
                        } />
                    </label>
                </div>
                <p class="text-xs text-slate-600">
                    {move ||if metric.get()==FinancialGoalMetric::GrossMargin {
                        "Ukuran dari penjualan terkonfirmasi setelah retur dan setelah pengurangan HPP."
                    }else{
                        "Ukuran dari saldo jurnal akun Kas Outlet dan Bank & Settlement yang tercatat di POS."
                    }}
                </p>
                <button class=PRIMARY type="submit">"Simpan target keuangan"</button>
            </fieldset>
        </form>
    }
}
