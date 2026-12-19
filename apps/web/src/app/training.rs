use leptos::prelude::*;
use newsystem_pos_shared_types::{format_wib_timestamp, TrainingLesson, TrainingQuizGrade};
use serde::Serialize;
use wasm_bindgen_futures::spawn_local;

use super::{browser_is_online, AppState};
use crate::api;

const FIELD: &str = "min-h-11 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm";
const BUTTON: &str = "min-h-11 rounded-lg border border-slate-300 bg-white px-3 text-sm font-semibold disabled:opacity-50";

pub(super) fn prioritize(
    items: &mut Vec<TrainingLesson>,
    sector: newsystem_pos_shared_types::SectorCode,
) {
    let id = format!("praktik-{}", sector.as_str());
    items.retain(|item| !item.id.starts_with("praktik-") || item.id == id);
    items.sort_by_key(|item| (item.first_passed_at.is_some(), item.id != id));
}

#[component]
pub(super) fn TeamTrainingView() -> impl IntoView {
    let app = expect_context::<AppState>();
    let lessons = RwSignal::new(Vec::<TrainingLesson>::new());
    let busy = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    let completed = RwSignal::new(0usize);
    let query = RwSignal::new(String::new());
    let load = move || {
        if busy.get_untracked() {
            return;
        }
        let Some(auth) = app.auth.get_untracked() else {
            return;
        };
        if !browser_is_online() {
            status.set("Sambungkan perangkat untuk membuka pelatihan.".into());
            return;
        }
        busy.set(true);
        status.set("Memuat pelatihan…".into());
        spawn_local(async move {
            match api::send_json::<(), Vec<TrainingLesson>>(
                "GET",
                "/api/v1/team-training/lessons",
                Some(&auth.token),
                None,
            )
            .await
            {
                Ok(mut items) => {
                    prioritize(&mut items, auth.sector);
                    let message = if items.is_empty() {
                        "Belum ada pelatihan yang tersedia."
                    } else {
                        ""
                    };
                    let _ = completed
                        .try_set(items.iter().filter(|l| l.first_passed_at.is_some()).count());
                    let _ = lessons.try_set(items);
                    let _ = status.try_set(message.into());
                }
                Err(error) => {
                    let _ = status.try_set(error.display_message());
                }
            }
            let _ = busy.try_set(false);
        });
    };
    Effect::new(move |_| load());
    view! {
        <section class="space-y-3" data-testid="team-training">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <h1 class="text-xl font-bold">"Belajar UMKM · Pelatihan tim"</h1>
                <button type="button" class=BUTTON disabled=move ||busy.get() on:click=move |_|load()>
                    "Muat ulang pelatihan"
                </button>
            </div>
            <input type="search" class=FIELD placeholder="Cari materi, misalnya stok atau harga" aria-label="Cari materi" on:input=move |e|query.set(event_target_value(&e).trim().to_lowercase()) />
            <p class="text-sm text-teal-800">{move ||lessons.with(|v|format!("{} dari {} materi lulus",completed.get(),v.len()))}</p>
            <p role="status" class="text-sm text-slate-700">{move ||status.get()}</p>
            <div class="grid items-start gap-3 lg:grid-cols-2">
                {move ||lessons.get().into_iter().map(|lesson|{let keywords=format!("{} {} {}",lesson.title,lesson.summary,lesson.body_markdown).to_lowercase();view! {<div hidden=move ||!keywords.contains(&query.get())><LessonCard completed=completed lesson=lesson /></div>}}).collect_view()}
            </div>
        </section>
    }
}

#[derive(Serialize)]
struct QuizSubmission {
    answers: Vec<usize>,
}

#[component]
fn LessonCard(lesson: TrainingLesson, completed: RwSignal<usize>) -> impl IntoView {
    let app = expect_context::<AppState>();
    let answers = RwSignal::new(vec![None; lesson.questions.len()]);
    let busy = RwSignal::new(false);
    let result = RwSignal::new(None::<(String, bool)>);
    let passed = RwSignal::new(
        lesson
            .first_passed_at
            .as_ref()
            .map(|date| format!("Kelulusan tercatat {}", format_wib_timestamp(date))),
    );
    let endpoint = format!("/api/v1/learning/lessons/{}/quiz", lesson.id);
    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        if busy.get_untracked() {
            return;
        }
        if !browser_is_online() {
            result.set(Some((
                "Sambungkan perangkat untuk mengirim kuis.".into(),
                true,
            )));
            return;
        }
        let Some(auth) = app.auth.get_untracked() else {
            return;
        };
        let Some(choices) = answers
            .get_untracked()
            .into_iter()
            .collect::<Option<Vec<_>>>()
        else {
            result.set(Some(("Pilih jawaban untuk semua pertanyaan.".into(), true)));
            return;
        };
        let endpoint = endpoint.clone();
        busy.set(true);
        result.set(None);
        spawn_local(async move {
            match api::send_json::<_, TrainingQuizGrade>(
                "POST",
                &endpoint,
                Some(&auth.token),
                Some(&QuizSubmission { answers: choices }),
            )
            .await
            {
                Ok(grade) => {
                    if grade.passed {
                        let _ = passed.try_update(|message| {
                            if message.is_none() {
                                completed.update(|n| *n += 1);
                                *message = Some("Kelulusan tercatat".into());
                            }
                        });
                    }
                    let message = if grade.passed { "Lulus" } else { "Belum lulus" };
                    let _ = result.try_set(Some((
                        format!("{message} · Nilai {}%", grade.score_pct),
                        false,
                    )));
                }
                Err(error) => {
                    let _ = result.try_set(Some((error.display_message(), true)));
                }
            }
            let _ = busy.try_set(false);
        });
    };
    view! {
        <details class="min-w-0 space-y-3 rounded-xl border border-slate-200 bg-white p-4"
            data-testid="training-lesson" data-lesson-id=lesson.id>
            <summary class="cursor-pointer font-semibold">{lesson.title}{move ||passed.get().map(|_|" · Lulus ✓")}</summary>
            <p class="text-xs text-slate-600">{lesson.course_title}</p>
            <p class="text-sm text-slate-700">{lesson.summary}</p>
            <p class="whitespace-pre-wrap break-words text-sm text-slate-900">{lesson.body_markdown}</p>
            <p class="text-sm font-semibold text-teal-800">{move ||passed.get().unwrap_or_default()}</p>
            <form on:submit=submit>
                <fieldset class="space-y-3" disabled=move ||busy.get()>
                    <legend class="mb-2 text-sm font-semibold">{format!("Nilai lulus {}%",lesson.passing_score_pct)}</legend>
                    {lesson.questions.into_iter().enumerate().map(|(index,question)|view! {
                        <label class="grid gap-1 text-sm">
                            {question.prompt}
                            <select class=FIELD required on:change=move |event| {
                                let value=event_target_value(&event).parse::<usize>().ok();
                                answers.update(|answers|answers[index]=value);
                            }>
                                <option value="">"Pilih jawaban"</option>
                                {question.options.into_iter().enumerate().map(|(index,option)|view! {
                                    <option value=index.to_string()>{option}</option>
                                }).collect_view()}
                            </select>
                        </label>
                    }).collect_view()}
                    <button type="submit" class="min-h-11 rounded-lg bg-teal-700 px-3 text-sm font-semibold text-white">
                        "Kirim jawaban"
                    </button>
                </fieldset>
            </form>
            <p role="status" data-testid="training-quiz-status"
                class=move ||if result.with(|value|value.as_ref().is_some_and(|(_,error)|*error)){
                    "text-sm text-rose-800"
                }else{"text-sm text-slate-700"}>
                {move ||result.get().map(|(message,_)|message).unwrap_or_default()}
            </p>
        </details>
    }
}
