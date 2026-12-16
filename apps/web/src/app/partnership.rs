use std::future::Future;

use leptos::prelude::*;
use newsystem_pos_shared_types::{
    new_uuid_v7, GrantPartnershipConsent, PartnershipAim, PartnershipApplication,
    PartnershipDetail, PartnershipScope, PartnershipStatus, PartnershipWorkspace,
    SavePartnershipApplication,
};
use wasm_bindgen_futures::spawn_local;

use super::{browser_is_online, AppState};
use crate::api::{self, ApiError};

const BASE: &str = "/api/v1/partnership/applications";
const FIELD: &str = "w-full min-w-0 rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm";
const BUTTON: &str = "min-h-11 rounded-lg border border-slate-300 bg-white px-3 text-sm font-semibold disabled:opacity-50";
const PRIMARY: &str =
    "min-h-11 rounded-lg bg-teal-800 px-3 text-sm font-semibold text-white disabled:opacity-50";

#[derive(Clone, Copy)]
struct Workspace {
    app: AppState,
    list: RwSignal<Option<PartnershipWorkspace>>,
    selected: RwSignal<Option<PartnershipDetail>>,
    busy: RwSignal<bool>,
    status: RwSignal<String>,
    pending: RwSignal<Option<(String, String)>>,
}

impl Workspace {
    fn run<F, T>(self, work: F)
    where
        F: FnOnce(String) -> T + 'static,
        T: Future<Output = Result<(), ApiError>> + 'static,
    {
        if self.busy.get_untracked() {
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        if !browser_is_online() {
            self.status
                .set("Sambungkan perangkat untuk mengelola pengajuan.".into());
            return;
        }
        self.busy.set(true);
        self.status.set(String::new());
        spawn_local(async move {
            let result = work(auth.token).await;
            let _ = self.busy.try_set(false);
            if let Err(error) = result {
                let _ = self.status.try_set(error.display_message());
            }
        });
    }

    async fn refresh(self, token: &str, before: Option<String>) -> Result<(), ApiError> {
        let path = before
            .as_ref()
            .map(|value| format!("{BASE}?before={}", js_sys::encode_uri_component(value)));
        let mut list: PartnershipWorkspace =
            api::send_json::<(), _>("GET", path.as_deref().unwrap_or(BASE), Some(token), None)
                .await?;
        if let Some(Some(mut old)) = self.list.try_get_untracked().filter(|_| before.is_some()) {
            old.applications.append(&mut list.applications);
            list.applications = old.applications;
        }
        let _ = self.list.try_set(Some(list));
        Ok(())
    }

    async fn open(self, token: &str, id: &str) -> Result<(), ApiError> {
        let detail =
            api::send_json::<(), _>("GET", &format!("{BASE}/{id}"), Some(token), None).await?;
        let _ = self.selected.try_set(Some(detail));
        Ok(())
    }

    fn key(self, fingerprint: String) -> String {
        if let Some((last, key)) = self.pending.get_untracked() {
            if last == fingerprint {
                return key;
            }
        }
        let key = new_uuid_v7();
        self.pending.set(Some((fingerprint, key.clone())));
        key
    }

    fn intake(self) -> bool {
        self.list
            .with(|list| list.as_ref().is_some_and(|list| list.intake_enabled))
    }
}

#[component]
pub(super) fn PartnershipView() -> impl IntoView {
    let workspace = Workspace {
        app: expect_context(),
        list: RwSignal::new(None),
        selected: RwSignal::new(None),
        busy: RwSignal::new(false),
        status: RwSignal::new(String::new()),
        pending: RwSignal::new(None),
    };
    Effect::new(move |_| {
        workspace.run(move |token| async move { workspace.refresh(&token, None).await })
    });
    view! {
        <section aria-labelledby="partnership-title" class="space-y-4">
            <header class="rounded-xl border border-slate-200 bg-white p-4">
                <h1 id="partnership-title" class="text-xl font-bold">"Growth Partnership"</h1>
                <p class="mt-1 text-sm text-slate-700">"Ajukan pendampingan atau kolaborasi secara sukarela. Tim meninjau masing-masing pengajuan. Pilihan berbagi ringkasan usaha tersedia setelah peninjau ditugaskan."</p>
                <a href="/partnership" class="mt-2 text-sm text-teal-800 underline">"Baca proses kemitraan"</a>
            </header>
            <p role="status" class="text-sm">{move || if workspace.busy.get() { "Memuat pengajuan…".into() } else { workspace.status.get() }}</p>
            {move || workspace.list.get().map(|list|view! {
                <div class="grid items-start gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
                    <section aria-label="Pengajuan usaha" class="space-y-3 rounded-xl border bg-white p-4">
                        <h2 class="font-semibold">"Pengajuan usaha"</h2>
                        {list.intake_enabled.then(||view! {
                            <button type="button" class=BUTTON disabled=move || workspace.busy.get()
                              on:click=move |_| workspace.selected.set(None)>"Pengajuan baru"</button>
                        })}
                        {list.applications.is_empty().then(|| view! {<p class="text-sm text-slate-600">"Belum ada pengajuan."</p>})}
                        <ul class="divide-y divide-slate-100">
                          {list.applications.into_iter().map(|case|view! {
                              <li>
                                <button type="button" class="flex w-full flex-wrap justify-between gap-1 py-3 text-left text-sm"
                                  disabled=move || workspace.busy.get()
                                  on:click=move |_| {
                                      let id=case.id.clone();
                                      workspace.run(move |token|async move { workspace.open(&token,&id).await });
                                  }>
                                    <strong class="min-w-0 break-words">{case.title}</strong><span>{case.status.label()}</span>
                                </button>
                              </li>
                          }).collect_view()}
                        </ul>
                        {list.next_before.map(|page|view! {
                            <button type="button" class=BUTTON disabled=move || workspace.busy.get()
                               on:click=move |_| {
                                   let page=page.clone();
                                   workspace.run(move |token|async move { workspace.refresh(&token,Some(page)).await });
                               }>"Muat pengajuan berikutnya"</button>
                        })}
                    </section>
                    {move || match workspace.selected.get() {
                        Some(detail)=>view! {<CaseDetail workspace=workspace detail=detail />}.into_any(),
                        None if workspace.intake()=>view! {<DraftForm workspace=workspace existing=None />}.into_any(),
                        None=>view! {<p class="rounded-lg border bg-white p-4 text-sm">"Pengajuan baru belum dibuka di lingkungan ini."</p>}.into_any(),
                    }}
                </div>
            })}
        </section>
    }
}

#[component]
fn DraftForm(workspace: Workspace, existing: Option<PartnershipApplication>) -> impl IntoView {
    let title = RwSignal::new(
        existing
            .as_ref()
            .map(|row| row.title.clone())
            .unwrap_or_default(),
    );
    let goals = RwSignal::new(
        existing
            .as_ref()
            .map(|row| row.goals.clone())
            .unwrap_or_default(),
    );
    let aim = RwSignal::new(
        existing
            .as_ref()
            .map(|row| row.aim)
            .unwrap_or(PartnershipAim::Mentoring),
    );
    let is_existing = existing.is_some();
    view! {
        <form class="space-y-3 rounded-xl border bg-white p-4" on:submit=move |event| {
            event.prevent_default();
            let entry=existing.clone();
            let title=title.get_untracked();
            let goals=goals.get_untracked();
            let aim=aim.get_untracked();
            let revision=entry.as_ref().map(|row|row.revision);
            let key=workspace.key(serde_json::json!([entry.as_ref().map(|row|&row.id),revision,&title,&goals,aim]).to_string());
            workspace.run(move |token|async move {
                let input=SavePartnershipApplication {idempotency_key:key,revision,title,goals,aim};
                let path=entry.as_ref().map(|row|format!("{BASE}/{}",row.id));
                let case:PartnershipApplication=api::send_json(
                  if entry.is_some(){"PUT"}else{"POST"},path.as_deref().unwrap_or(BASE),Some(&token),Some(&input)
                ).await?;
                let _=workspace.pending.try_set(None);
                workspace.open(&token,&case.id).await?;
                workspace.refresh(&token,None).await?;
                let _=workspace.status.try_set("Draf pengajuan tersimpan.".into());
                Ok(())
            });
        }>
            <h2 class="font-semibold">{if is_existing {"Perbarui pengajuan"}else{"Pengajuan baru"}}</h2>
            <fieldset disabled=move || workspace.busy.get() class="grid gap-3">
                <label class="grid gap-1 text-sm">"Judul pengajuan"
                    <input class=FIELD required maxlength="100" prop:value=move || title.get()
                        on:input=move |event| title.set(event_target_value(&event)) />
                </label>
                <label class="grid gap-1 text-sm">"Tujuan kemitraan"
                    <select class=FIELD prop:value=move || aim.get().code()
                        on:change=move |event| aim.set(match event_target_value(&event).as_str() {
                            "commercial_collaboration"=>PartnershipAim::CommercialCollaboration,
                            "growth_review"=>PartnershipAim::GrowthReview,
                            _=>PartnershipAim::Mentoring,
                        })>
                        {[PartnershipAim::Mentoring,PartnershipAim::CommercialCollaboration,PartnershipAim::GrowthReview].into_iter()
                            .map(|kind|view! {<option value=kind.code() selected=aim.with_untracked(|value|*value==kind)>{kind.label()}</option>}).collect_view()}
                    </select>
                </label>
                <label class="grid gap-1 text-sm">"Kebutuhan dan hasil yang diharapkan"
                    <textarea class=FIELD required maxlength="1000" rows="4" prop:value=move || goals.get()
                        on:input=move |event| goals.set(event_target_value(&event))></textarea>
                </label>
                <button class=PRIMARY>"Simpan draf pengajuan"</button>
            </fieldset>
        </form>
    }
}

fn update_case(workspace: Workspace, id: String, revision: i64, action: &'static str) {
    workspace.run(move |token| async move {
        let _: PartnershipApplication = api::send_json(
            "POST",
            &format!("{BASE}/{id}/{action}"),
            Some(&token),
            Some(&serde_json::json!({"revision":revision})),
        )
        .await?;
        workspace.open(&token, &id).await?;
        workspace.refresh(&token, None).await?;
        let _ = workspace.status.try_set(if action == "submit" {
            "Pengajuan dikirim.".into()
        } else {
            "Pengajuan ditarik.".into()
        });
        Ok(())
    });
}

#[component]
fn CaseDetail(workspace: Workspace, detail: PartnershipDetail) -> impl IntoView {
    let case = detail.application;
    let can_edit = matches!(
        case.status,
        PartnershipStatus::Draft | PartnershipStatus::NeedsInfo
    );
    let submit_id = case.id.clone();
    let withdraw_id = case.id.clone();
    let agreed = RwSignal::new(false);
    let revision = case.revision;
    let active = case.status.open();
    view! {
        <div class="space-y-3 min-w-0">
            <section class="space-y-3 rounded-xl border bg-white p-4">
                <h2 class="font-semibold break-words">{case.title.clone()}</h2>
                <p class="text-sm text-teal-900">{case.status.label()}</p>
                <p class="whitespace-pre-wrap break-words text-sm">{case.goals.clone()}</p>
                {case.reviewer_name.clone().map(|name|view! {<p class="text-sm">{format!("Peninjau {name}")}</p>})}
                {case.public_message.clone().map(|message|view! {<p class="text-sm">{message}</p>})}
                {can_edit.then(||view! {
                    <div class="space-y-2">
                        <label class="flex items-start gap-2 text-sm">
                            <input type="checkbox" on:change=move |event| agreed.set(event_target_checked(&event)) />
                            "Saya ingin mengirim tujuan dan penjelasan ini ke tim kemitraan untuk ditinjau."
                        </label>
                        <button type="button" class=PRIMARY disabled=move || !agreed.get() || workspace.busy.get() || !workspace.intake()
                            on:click=move |_|update_case(workspace,submit_id.clone(),revision,"submit")>"Kirim pengajuan"</button>
                    </div>
                })}
                {active.then(||view! {
                    <button type="button" class=BUTTON disabled=move || workspace.busy.get()
                        on:click=move |_| {
                            if web_sys::window().is_some_and(|window|window.confirm_with_message("Tarik pengajuan dan cabut izin berbagi data?").unwrap_or(false)) {
                                update_case(workspace,withdraw_id.clone(),revision,"withdraw");
                            }
                        }>"Tarik pengajuan"</button>
                })}
                <details class="text-sm">
                    <summary class="cursor-pointer font-semibold">"Riwayat status"</summary>
                    <ul class="divide-y divide-slate-100">
                        {detail.timeline.into_iter().map(|entry|view! {
                            <li class="py-2"><strong>{entry.status.label()}</strong> " · " {newsystem_pos_shared_types::format_wib_timestamp(&entry.at)}
                                {entry.public_message.map(|message|view! { <p>{message}</p> })}
                            </li>
                        }).collect_view()}
                    </ul>
                </details>
            </section>
            {can_edit.then(||view! {<DraftForm workspace=workspace existing=Some(case.clone()) />})}
            <ConsentPanel workspace=workspace application=case consents=detail.consents />
        </div>
    }
}

#[component]
fn ConsentPanel(
    workspace: Workspace,
    application: PartnershipApplication,
    consents: Vec<newsystem_pos_shared_types::PartnershipConsent>,
) -> impl IntoView {
    let score = RwSignal::new(false);
    let financial = RwSignal::new(false);
    let days = RwSignal::new(30u32);
    let key = application.id.clone();
    let recipient = application.reviewer_id.clone();
    let can_grant = application.status.open() && recipient.is_some();
    view! {
        <section class="space-y-3 rounded-xl border bg-white p-4">
            <h3 class="font-semibold">"Persetujuan berbagi ringkasan"</h3>
            <p class="text-sm text-slate-700">"Izin berlaku untuk peninjau dan kasus ini selama masa yang dipilih. Catatan transaksi pelanggan dan kontak pribadi tetap di POS."</p>
            {(can_grant).then(||view! {
                <form class="space-y-2" on:submit=move |event| {
                    event.prevent_default();
                    let Some(recipient_id)=recipient.clone() else { return };
                    let Some(policy_version)=workspace.list.get_untracked().map(|list|list.consent_policy_version) else { return };
                    let scopes=[
                        score.get_untracked().then_some(PartnershipScope::GrowthSummary),
                        financial.get_untracked().then_some(PartnershipScope::FinancialSummary),
                    ].into_iter().flatten().collect::<Vec<_>>();
                    if scopes.is_empty() { return; }
                    let days=days.get_untracked();
                    let id=key.clone();
                    let grant_id=workspace.key(serde_json::json!([&id,&recipient_id,&scopes,days,&policy_version]).to_string());
                    workspace.run(move |token|async move {
                        let detail=api::send_json("POST",&format!("{BASE}/{id}/consent"),Some(&token),
                            Some(&GrantPartnershipConsent{idempotency_key:grant_id,recipient_id,scopes,days,policy_version})).await?;
                        let _=workspace.pending.try_set(None);
                        let _=workspace.selected.try_set(Some(detail));
                        let _=workspace.status.try_set("Persetujuan berbagi ringkasan tersimpan.".into());
                        Ok(())
                    });
                }>
                    <fieldset class="grid gap-2 text-sm" disabled=move ||workspace.busy.get()||!workspace.intake()>
                        <label class="flex items-start gap-2"><input type="checkbox" on:change=move |event|score.set(event_target_checked(&event)) />"Skor, cakupan bukti, dan periode penilaian"</label>
                        <label class="flex items-start gap-2"><input type="checkbox" on:change=move |event|financial.set(event_target_checked(&event)) />"Ringkasan omzet, HPP, biaya, dan jumlah transaksi periode penilaian"</label>
                        <label class="grid gap-1">"Izin berlaku (hari)"
                            <input type="number" class=FIELD min="1" max="90" step="1" required prop:value=move ||days.get()
                                on:input=move |event|days.set(event_target_value(&event).parse().unwrap_or(0)) />
                        </label>
                        <button class=PRIMARY disabled=move ||!score.get()&&!financial.get()>"Berikan izin sesuai pilihan"</button>
                    </fieldset>
                </form>
            })}
            <ul class="divide-y divide-slate-100">
                {consents.into_iter().map(|consent| {
                    let application_id=application.id.clone();
                    view! {
                        <li class="flex flex-wrap items-center justify-between gap-2 py-2 text-sm">
                            <div><strong>{consent.recipient_name}</strong>
                                <p>{format!("{} · sampai {}",if consent.active {"Aktif"}else{"Berakhir"},newsystem_pos_shared_types::format_wib_timestamp(&consent.expires_at))}</p>
                                <p class="text-xs text-slate-600">{consent.scopes.iter().map(|scope|match scope {
                                    PartnershipScope::GrowthSummary=>"Ringkasan skor",PartnershipScope::FinancialSummary=>"Ringkasan keuangan",
                                }).collect::<Vec<_>>().join(" · ")}</p>
                            </div>
                            {consent.active.then(||view! {
                                <button type="button" class=BUTTON disabled=move || workspace.busy.get()
                                    on:click=move |_| {
                                        let id=application_id.clone();
                                        let consent_id=consent.id.clone();
                                        workspace.run(move |token|async move {
                                            let detail=api::send_json("POST",&format!("{BASE}/{id}/consent/revoke"),Some(&token),
                                                Some(&serde_json::json!({"consent_id":consent_id}))).await?;
                                            let _=workspace.selected.try_set(Some(detail));
                                            let _=workspace.status.try_set("Izin berbagi ringkasan dicabut.".into());
                                            Ok(())
                                        });
                                    }>"Cabut izin"</button>
                            })}
                        </li>
                    }
                }).collect_view()}
            </ul>
        </section>
    }
}
