mod goals;

use leptos::prelude::*;
use newsystem_pos_shared_types::{
    format_wib_timestamp, BusinessLevel, GrowthMeasureUnit, GrowthMission, GrowthProgression,
    MissionVerification, MoneyIdr, SyncOperatingMode,
};
use wasm_bindgen_futures::spawn_local;

use super::{browser_is_online, AppState, BUTTON};
use crate::api;

const REFRESH: &str = "/api/v1/growth/progression/refresh";

#[derive(Clone, Copy)]
struct ProgressWorkspace {
    app: AppState,
    data: RwSignal<Option<GrowthProgression>>,
    busy: RwSignal<bool>,
    status: RwSignal<Option<(String, bool)>>,
}

impl ProgressWorkspace {
    fn start(self) -> Option<String> {
        if self.busy.get_untracked() {
            return None;
        }
        if !browser_is_online() {
            self.status.set(Some((
                "Sambungkan perangkat untuk memverifikasi progres.".into(),
                true,
            )));
            return None;
        }
        let auth = self.app.auth.get_untracked()?;
        self.status.set(None);
        self.busy.set(true);
        Some(auth.token)
    }

    async fn load(self, token: &str) -> Result<(), api::ApiError> {
        let result =
            api::send_json::<(), GrowthProgression>("POST", REFRESH, Some(token), None).await?;
        let _ = self.data.try_set(Some(result));
        Ok(())
    }

    fn unavailable(self) -> bool {
        self.busy.get() || self.app.sync_mode.get() == SyncOperatingMode::Offline
    }

    fn finish(self, result: Result<(), api::ApiError>, message: &'static str) {
        let status = match result {
            Ok(()) => (!message.is_empty()).then(|| (message.into(), false)),
            Err(error) => Some((error.display_message(), true)),
        };
        let _ = self.status.try_set(status);
        let _ = self.busy.try_set(false);
    }

    fn refresh(self, announce: bool) {
        let Some(token) = self.start() else { return };
        spawn_local(async move {
            let result = self.load(&token).await;
            self.finish(
                result,
                if announce {
                    "Progres sudah diperbarui."
                } else {
                    ""
                },
            );
        });
    }
}

#[component]
pub(super) fn GrowthProgressionPanel() -> impl IntoView {
    let workspace = ProgressWorkspace {
        app: expect_context::<AppState>(),
        data: RwSignal::new(None),
        busy: RwSignal::new(false),
        status: RwSignal::new(None),
    };
    Effect::new(move |_| workspace.refresh(false));
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center justify-between gap-2" aria-live="polite">
                <p class=move || if workspace.status.with(|status| status.as_ref().is_some_and(|(_, failed)| *failed)) {
                    "text-sm text-rose-800"
                } else { "text-sm text-slate-700" } data-testid="growth-progression-status">
                    {move || {
                        if workspace.busy.get() { return "Memverifikasi catatan usaha…".to_owned(); }
                        workspace.status.get().map(|(message, _)| message).unwrap_or_default()
                    }}
                </p>
                <button type="button" class=BUTTON disabled=move || workspace.unavailable()
                    on:click=move |_| workspace.refresh(true)>
                    "Verifikasi progres"
                </button>
            </div>
            {move || workspace.data.get().map(|data| view! { <BusinessLevelPanel data=data /> })}
            <goals::FinancialGoalsPanel workspace=workspace />
            {move || workspace.data.get().map(|data| view! { <MissionsPanel data=data /> })}
        </div>
    }
}

fn level_name(level: Option<BusinessLevel>) -> &'static str {
    level.map(BusinessLevel::name).unwrap_or("Belum ada level")
}

fn measure_text(value: i64, unit: GrowthMeasureUnit) -> String {
    match unit {
        GrowthMeasureUnit::Records => value.to_string(),
        GrowthMeasureUnit::Days => format!("{value} hari"),
        GrowthMeasureUnit::BasisPoints => super::percent(value),
        GrowthMeasureUnit::Rupiah => MoneyIdr(value).format_idr(),
    }
}

#[component]
fn BusinessLevelPanel(data: GrowthProgression) -> impl IntoView {
    let current = level_name(data.current_level);
    let highest = level_name(data.highest_level);
    let period = format!(
        "{} sampai {} WIB · aturan v{}",
        data.period_start, data.period_end, data.level_rule_version
    );
    view! {
        <section class="scroll-mt-4 space-y-3 rounded-xl border border-slate-200 bg-white p-4"
            id="growth-level" aria-labelledby="growth-level-title">
            <div>
                <h2 id="growth-level-title" class="text-lg font-bold">"Level bisnis"</h2>
                <p class="text-sm text-slate-600">{period}</p>
            </div>
            <dl class="grid gap-2 sm:grid-cols-2">
                <div class="rounded-lg bg-teal-50 p-3">
                    <dt class="text-sm text-slate-700">"Level dari data saat ini"</dt>
                    <dd class="mt-1 text-xl font-extrabold text-teal-950" data-testid="growth-current-level">{current}</dd>
                </div>
                <div class="rounded-lg bg-slate-100 p-3">
                    <dt class="text-sm text-slate-700">"Level tertinggi tercatat"</dt>
                    <dd class="mt-1 text-xl font-extrabold text-slate-900" data-testid="growth-highest-level">{highest}</dd>
                </div>
            </dl>
            {data.next_level.map(|next| view! {
                <div class="rounded-lg border border-slate-200 p-3">
                    <h3 class="font-semibold">{format!("Syarat menuju {}",next.level.name())}</h3>
                    <ul class="mt-1 divide-y" data-testid="growth-level-criteria">
                        {next.criteria.into_iter().map(|criterion| {
                            let measured = criterion.observed.map(|value|measure_text(value,criterion.unit))
                                .unwrap_or_else(||"Belum cukup data".into());
                            let label = if criterion.met() {"Terpenuhi"}else{"Dalam proses"};
                            view! {
                                <li class="flex flex-wrap justify-between gap-2 py-2 text-sm">
                                    <div><strong>{criterion.label}</strong>
                                        <p class="text-xs text-slate-600">
                                            {format!("{} · minimum {}",measured,measure_text(criterion.minimum,criterion.unit))}
                                        </p>
                                    </div>
                                    <span class="text-xs font-medium text-slate-700">{label}</span>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                </div>
            })}
            {(!data.level_history.is_empty()).then(|| view! {
                <details class="rounded-lg border border-slate-200 p-3" data-testid="growth-level-history">
                    <summary class="cursor-pointer font-semibold">"Riwayat level"</summary>
                    <ul class="mt-2 space-y-2">
                        {data.level_history.into_iter().map(|entry| view! {
                            <li class="text-sm">
                                <strong>{entry.level.name()}</strong>
                                <p class="text-xs text-slate-600">
                                    {format!("{} · bukti hingga {} WIB · v{}",format_wib_timestamp(&entry.earned_at),
                                        entry.measured_through,entry.rule_version)}
                                </p>
                            </li>
                        }).collect_view()}
                    </ul>
                </details>
            })}
            <a href="/growth/levels" class="inline-flex min-h-11 items-center text-sm text-teal-800 underline">"Panduan enam level"</a>
        </section>
    }
}

#[component]
fn MissionCard(mission: GrowthMission) -> impl IntoView {
    let verification = match mission.verification {
        MissionVerification::System => "Bukti POS",
        MissionVerification::Academy => "Bukti Academy",
    };
    let complete = mission.award.is_some();
    let actual = mission
        .award
        .as_ref()
        .map_or(mission.actual, |award| award.actual);
    let required = mission
        .award
        .as_ref()
        .map_or(mission.required, |award| award.required);
    view! {
        <li class="min-w-0 space-y-2 rounded-lg border border-slate-200 p-3" data-testid=format!("growth-mission-{}",mission.code)>
            <div class="flex flex-wrap justify-between gap-2">
                <h3 class="font-semibold">{mission.title}</h3>
                <p class="text-sm font-semibold text-teal-900">{format!("{} XP",mission.xp)}</p>
            </div>
            <p class="text-sm text-slate-700">{mission.benefit}</p>
            <p class="text-sm text-slate-700">{mission.requirement}</p>
            <progress class="w-full" aria-label="Progres misi" max=required value=actual.min(required)></progress>
            <p class="text-xs font-semibold text-slate-700">
                {format!("{actual} / {required} · {verification}")}
                {complete.then_some(" · Terverifikasi")}
            </p>
            <p class="text-xs text-slate-600">{mission.evidence}</p>
            {mission.award.map(|award|view! {
                <p class="text-xs text-slate-600">{format!("{} · aturan v{}",format_wib_timestamp(&award.earned_at),award.rule_version)}</p>
            })}
        </li>
    }
}

#[component]
fn MissionsPanel(data: GrowthProgression) -> impl IntoView {
    view! {
        <section class="scroll-mt-4 space-y-3 rounded-xl border border-slate-200 bg-white p-4"
            id="growth-missions" aria-labelledby="growth-missions-title">
            <div class="flex flex-wrap items-baseline justify-between gap-2">
                <h2 id="growth-missions-title" class="text-lg font-bold">"Misi usaha"</h2>
                <p class="font-semibold text-teal-900" data-testid="growth-total-xp">{format!("{} XP",data.total_xp)}</p>
            </div>
            <p class="text-sm text-slate-600">"XP tercatat setelah bukti misi terverifikasi. Kriteria level dinilai dari catatan usaha."</p>
            <ul class="grid gap-3 md:grid-cols-2">
                {data.missions.into_iter().map(|mission|view! {<MissionCard mission=mission />}).collect_view()}
            </ul>
            {(!data.mission_history.is_empty()).then(|| view! {
                <details class="rounded-lg border border-slate-200 p-3">
                    <summary class="cursor-pointer font-semibold">"Riwayat verifikasi misi"</summary>
                    <ul class="mt-2 space-y-2">
                        {data.mission_history.into_iter().map(|award|view! {
                            <li class="text-sm">
                                <strong>{award.title}</strong>
                                <p class="text-xs text-slate-600">
                                    {format!("{} XP · {} sampai {} WIB · v{}",award.xp,award.measured_from,
                                        award.measured_through,award.rule_version)}
                                </p>
                            </li>
                        }).collect_view()}
                    </ul>
                </details>
            })}
            <a href="/learn" class="inline-flex min-h-11 items-center text-sm text-teal-800 underline">"Buka materi Academy"</a>
        </section>
    }
}
