use super::*;
use newsystem_pos_shared_types::{VisionRequest, VisionResult, VisionTask};

#[component]
pub(super) fn VisionChoice(enabled: RwSignal<bool>, busy: RwSignal<bool>) -> impl IntoView {
    view! {
        <label class="flex gap-2 items-start text-sm">
            <input type="checkbox" disabled=move ||busy.get() prop:checked=move ||enabled.get()
                on:change=move |e|enabled.set(event_target_checked(&e))/>
            <span>"Gunakan Agnes AI Vision"
                <small class="block">"Kirim foto pilihan yang diperkecil ke Agnes AI. Hindari data pribadi. Jika tidak tersedia, gunakan pembacaan lokal."</small>
            </span>
        </label>
    }
}

pub(super) async fn scan(
    app: AppState,
    file: &web_sys::File,
    task: VisionTask,
) -> Option<VisionResult> {
    if !browser_is_online() {
        return None;
    }
    let auth = app.auth.try_get_untracked()??;
    let jpeg = menu::resize(file.clone(), 1600., 1_200_000).await.ok()?;
    if app.auth.try_get_untracked()??.token != auth.token {
        return None;
    }
    let result: VisionResult = api::send_json(
        "POST",
        "/api/v1/vision",
        Some(&auth.token),
        Some(&VisionRequest { task, jpeg }),
    )
    .await
    .ok()?;
    (!result.items.is_empty()).then_some(result)
}
