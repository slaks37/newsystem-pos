use std::future::Future;

use leptos::prelude::*;
use newsystem_pos_domain::normalize_operation_goal;
use newsystem_pos_shared_types::{
    format_wib_timestamp, new_uuid_v7, CreateOperationGoal, GrowthOperationsWorkspace,
    GrowthTargetArchive, OperationEvidence, OperationGoal, OperationMetric, SyncOperatingMode,
};
use wasm_bindgen_futures::spawn_local;

use super::{
    browser_is_online, parse_percent, percent, ActiveTab, AppState, BUTTON, FIELD, PRIMARY,
};
use crate::api;

const VERIFY: &str = "/api/v1/growth/operations/verify";
pub(super) const GOALS: &str = "/api/v1/growth/operation-goals";

#[derive(Clone, Copy)]
struct Workspace {
    app: AppState,
    data: RwSignal<Option<GrowthOperationsWorkspace>>,
    busy: RwSignal<bool>,
    status: RwSignal<Option<(String, bool)>>,
}

impl Workspace {
    fn unavailable(self) -> bool {
        self.busy.get() || self.app.sync_mode.get() == SyncOperatingMode::Offline
    }

    fn run<Fut>(self, success: &'static str, action: impl FnOnce(String) -> Fut + 'static)
    where
        Fut: Future<Output = Result<(), api::ApiError>> + 'static,
    {
        if self.busy.get_untracked() {
            return;
        }
        if !browser_is_online() {
            self.status.set(Some((
                "Sambungkan perangkat untuk memuat target operasional.".into(),
                true,
            )));
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        self.busy.set(true);
        self.status.set(None);
        spawn_local(async move {
            let result = async {
                action(auth.token.clone()).await?;
                let report = api::send_json::<(), GrowthOperationsWorkspace>(
                    "POST",
                    VERIFY,
                    Some(&auth.token),
                    None,
                )
                .await?;
                let _ = self.data.try_set(Some(report));
                Ok::<_, api::ApiError>(())
            }
            .await;
            let status = match result {
                Ok(()) => (!success.is_empty()).then(|| (success.into(), false)),
                Err(error) => Some((error.display_message(), true)),
            };
            let _ = self.status.try_set(status);
            let _ = self.busy.try_set(false);
        });
    }
}

#[component]
pub(super) fn OperationsPanel(refresh: RwSignal<u32>) -> impl IntoView {
    let workspace = Workspace {
        app: expect_context::<AppState>(),
        data: RwSignal::new(None),
        busy: RwSignal::new(false),
        status: RwSignal::new(None),
    };
    Effect::new(move |_| {
        refresh.track();
        workspace.run("", |_| async { Ok(()) });
    });
    view! {
        <section id="growth-operations" aria-labelledby="growth-operations-title"
            class="scroll-mt-4 space-y-3 rounded-xl border border-slate-200 bg-white p-4">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <h2 id="growth-operations-title" class="text-lg font-bold">"Target outlet, stok, dan tim"</h2>
                <button type="button" class=BUTTON disabled=move ||workspace.unavailable()
                    on:click=move |_|workspace.run("Target operasional diperbarui.", |_|async {Ok(())})>
                    "Verifikasi target operasional"
                </button>
            </div>
            <p role="status" data-testid="growth-operations-status"
                class=move || if workspace.status.with(|item|item.as_ref().is_some_and(|(_,failed)|*failed)) {
                    "text-sm text-rose-800"
                } else { "text-sm text-slate-700" }>
                {move || if workspace.busy.get() {"Memuat target operasional…".into()} else {
                    workspace.status.get().map(|(message,_)|message).unwrap_or_default()
                }}
            </p>
            <div class="flex flex-wrap gap-2">
                <button type="button" class=BUTTON on:click=move |_|workspace.app.active_tab.set(ActiveTab::Devices)>
                    "Kelola outlet dan staf"
                </button>
                <button type="button" class=BUTTON on:click=move |_|workspace.app.active_tab.set(ActiveTab::Stocktake)>
                    "Buka stok opname"
                </button>
                <button type="button" class=BUTTON on:click=move |_|workspace.app.active_tab.set(ActiveTab::Training)>
                    "Buka pelatihan tim"
                </button>
            </div>
            <div class="grid items-start gap-4 lg:grid-cols-2">
                <div class="min-w-0 space-y-2">
                    {move || workspace.data.get().map(|data|view! {
                        {data.goals.is_empty().then(||view! {
                            <p class="text-sm text-slate-600">"Belum ada target outlet, stok, atau tim."</p>
                        })}
                        <ul class="divide-y divide-slate-200">
                            {data.goals.into_iter().map(|goal|view!{<GoalCard workspace=workspace goal=goal />}).collect_view()}
                        </ul>
                        {(!data.archived_goals.is_empty()).then(||view! {
                            <details class="rounded-lg border border-slate-200 p-3" data-testid="operation-archive">
                                <summary class="cursor-pointer text-sm font-semibold">"Arsip target operasional"</summary>
                                <ul class="divide-y divide-slate-200">
                                    {data.archived_goals.into_iter().map(|goal|view!{<GoalCard workspace=workspace goal=goal />}).collect_view()}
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

fn value(metric: OperationMetric, number: i64) -> String {
    match metric {
        OperationMetric::OutletExpansion => format!("{number} outlet"),
        OperationMetric::StockAccuracy => percent(number),
        OperationMetric::TeamTraining => format!("{number} staf"),
    }
}

fn evidence_text(evidence: OperationEvidence) -> String {
    match evidence {
        OperationEvidence::OutletExpansion { new_outlets, operating_outlets, registered_outlets } => format!(
            "{new_outlets} outlet tambahan mencatat penjualan pertama terverifikasi. {operating_outlets} dari {registered_outlets} outlet pernah berjualan sampai akhir pengamatan."
        ),
        OperationEvidence::StockAccuracy { eligible_products,checked_products,matching_products,minimum_products,.. } => format!(
            "{matching_products} dari {checked_products} produk yang diperiksa cocok sebelum koreksi. Perlu memeriksa setidaknya {minimum_products} dari {eligible_products} produk aktif."
        ),
        OperationEvidence::TeamTraining { eligible_staff,trained_staff } => format!(
            "{trained_staff} dari {eligible_staff} staf aktif pertama kali lulus setidaknya satu kuis Academy dalam periode ini."
        ),
    }
}

#[component]
fn GoalCard(workspace: Workspace, goal: OperationGoal) -> impl IntoView {
    let archived = goal.archived_at.is_some();
    let metric = goal.metric;
    let progress = goal.progress.as_ref().and_then(OperationEvidence::value);
    let baseline = goal.baseline.as_ref().and_then(OperationEvidence::value);
    let measured = goal.measured_through;
    let id = goal.id;
    view! {
        <li class="space-y-2 py-3" data-testid="operation-goal">
            <div class="flex flex-wrap items-start justify-between gap-2">
                <div class="min-w-0"><h3 class="break-words font-semibold">{goal.label}</h3>
                    <p class="text-xs text-slate-600">{metric.label()}</p>
                </div>
                <p class="text-sm font-semibold">{value(metric,goal.target_value)}</p>
            </div>
            <p class="text-xs text-slate-600">{format!("{} sampai {} WIB",goal.starts_on,goal.due_on)}</p>
            {(!archived).then(||view! {
                <dl class="space-y-1 text-sm">
                    <div><dt class="font-semibold">"Hasil tercatat"</dt>
                        <dd data-testid="operation-progress">
                            {progress.map(|number|value(metric,number)).unwrap_or_else(||if measured.is_none() {
                                "Periode belum mulai".into()
                            }else{"Belum cukup data".into()})}
                            {progress.filter(|number|*number>=goal.target_value).map(|_|" · Target tercapai")}
                        </dd>
                        {measured.map(|day|view! {<dd class="text-xs text-slate-600">{format!("Bukti hingga {day} WIB")}</dd>})}
                    </div>
                    <div><dt class="font-semibold">"Pembanding"</dt>
                        <dd data-testid="operation-baseline">{baseline.map(|number|value(metric,number)).unwrap_or_else(||"Belum cukup data".into())}</dd>
                        <dd class="text-xs text-slate-600">{format!("{} sampai {} WIB",goal.baseline_start,goal.baseline_end)}</dd>
                    </div>
                </dl>
                {goal.progress.map(|report|view! {<p class="text-xs text-slate-700">{evidence_text(report)}</p>})}
            })}
            {goal.achievement.map(|proof|view! {
                <div class="space-y-1 rounded bg-teal-50 p-2 text-xs text-teal-950" data-testid="operation-achievement">
                    <p>{format!("Capaian pertama {} · bukti hingga {} WIB · {}",
                        proof.evidence.value().map(|number|value(metric,number)).unwrap_or_default(),
                        proof.measured_through,format_wib_timestamp(&proof.recorded_at))}</p>
                    <p>{evidence_text(proof.evidence)}</p>
                </div>
            })}
            {(!archived).then(||view! {
                <button type="button" class=BUTTON disabled=move ||workspace.unavailable()
                    on:click=move |_| {
                        let endpoint=format!("{GOALS}/{id}/archive");
                        workspace.run("Target operasional diarsipkan.", move |token|async move {
                            let _: GrowthTargetArchive=api::send_json::<(),_>("POST",&endpoint,Some(&token),None).await?;
                            Ok(())
                        });
                    }>"Arsipkan target operasional"</button>
            })}
        </li>
    }
}

fn instructions(metric: OperationMetric) -> &'static str {
    match metric {
        OperationMetric::OutletExpansion => "Outlet tambahan masuk hitungan saat penjualan bersih pertama diterima dan terverifikasi.",
        OperationMetric::StockAccuracy => "Akurasi memakai opname terakhir yang diposting per produk. Cakupan minimum 30% produk aktif dan minimal 3 produk jika tersedia.",
        OperationMetric::TeamTraining => "Setiap staf aktif dihitung satu kali jika pertama kali lulus salah satu kuis Academy selama periode target.",
    }
}

#[component]
fn GoalForm(workspace: Workspace) -> impl IntoView {
    let metric = RwSignal::new(OperationMetric::OutletExpansion);
    let label = RwSignal::new(String::new());
    let target = RwSignal::new(String::new());
    let start = RwSignal::new(String::new());
    let due = RwSignal::new(String::new());
    let key = RwSignal::new(new_uuid_v7());
    Effect::new(move |_| {
        let today = workspace
            .data
            .with(|data| data.as_ref().map(|data| data.today.clone()));
        if start.get_untracked().is_empty() {
            if let Some(today) = today {
                start.set(today);
            }
        }
    });
    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        let kind = metric.get_untracked();
        let entered = target.get_untracked();
        let value = match kind {
            OperationMetric::StockAccuracy => parse_percent(&entered),
            _ => entered.trim().parse::<i64>().ok(),
        }
        .unwrap_or_default();
        let mut command = CreateOperationGoal {
            idempotency_key: key.get_untracked(),
            label: label.get_untracked(),
            metric: kind,
            target_value: value,
            starts_on: start.get_untracked(),
            due_on: due.get_untracked(),
        };
        if let Err(error) = normalize_operation_goal(&mut command) {
            workspace.status.set(Some((error.to_string(), true)));
            return;
        }
        workspace.run("Target operasional tersimpan.", move |token| async move {
            let _: OperationGoal =
                api::send_json("POST", GOALS, Some(&token), Some(&command)).await?;
            let _ = label.try_set(String::new());
            let _ = target.try_set(String::new());
            let _ = key.try_set(new_uuid_v7());
            Ok(())
        });
    };
    view! {
        <form class="min-w-0 space-y-3 rounded-lg border border-slate-200 p-3" on:submit=submit>
            <h3 class="font-semibold">"Buat target operasional"</h3>
            <fieldset class="grid gap-3 text-sm" disabled=move ||workspace.unavailable() ||workspace.data.with(Option::is_none)>
                <label class="grid gap-1">"Jenis target"
                    <select class=FIELD prop:value=move ||metric.get().code() on:change=move |event| {
                        let code=event_target_value(&event);
                        if let Some(kind)=OperationMetric::ALL.into_iter().find(|kind|kind.code()==code) {
                            metric.set(kind);
                            target.set(String::new());
                            key.set(new_uuid_v7());
                        }
                    }>
                        {OperationMetric::ALL.into_iter().map(|kind|view! {<option value=kind.code()>{kind.label()}</option>}).collect_view()}
                    </select>
                </label>
                <label class="grid gap-1">"Nama sasaran operasional"
                    <input class=FIELD required maxlength="80" prop:value=move ||label.get() on:input=move |event|{
                        label.set(event_target_value(&event)); key.set(new_uuid_v7());
                    }/>
                </label>
                <label class="grid gap-1">
                    {move ||match metric.get() {
                        OperationMetric::OutletExpansion=>"Jumlah outlet baru",
                        OperationMetric::StockAccuracy=>"Akurasi stok (%)",
                        OperationMetric::TeamTraining=>"Jumlah staf yang lulus",
                    }}
                    <input class=FIELD required maxlength="12"
                        inputmode=move ||if metric.get()==OperationMetric::StockAccuracy {"decimal"}else{"numeric"}
                        prop:value=move ||target.get() on:input=move |event|{
                            target.set(event_target_value(&event)); key.set(new_uuid_v7());
                        }/>
                </label>
                <div class="grid gap-2 sm:grid-cols-2">
                    <label class="grid min-w-0 gap-1">"Awal periode operasional"
                        <input class=FIELD type="date" required prop:value=move ||start.get() on:input=move |event|{
                            start.set(event_target_value(&event)); key.set(new_uuid_v7());
                        }/>
                    </label>
                    <label class="grid min-w-0 gap-1">"Tenggat operasional"
                        <input class=FIELD type="date" required prop:value=move ||due.get() on:input=move |event|{
                            due.set(event_target_value(&event)); key.set(new_uuid_v7());
                        }/>
                    </label>
                </div>
                <p class="text-xs text-slate-600">{move ||instructions(metric.get())}</p>
                <button class=PRIMARY type="submit">"Simpan target operasional"</button>
            </fieldset>
        </form>
    }
}
