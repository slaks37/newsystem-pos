use leptos::prelude::*;
use newsystem_pos_shared_types::{new_uuid_v7, CreateGrowthOutlet, GrowthOutlet};
use wasm_bindgen_futures::spawn_local;

use super::{browser_is_online, AppState};
use crate::api;

const OUTLETS: &str = "/api/v1/growth/outlets";

#[component]
pub(super) fn OutletSetup(
    outlets: RwSignal<Vec<GrowthOutlet>>,
    selected: RwSignal<String>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let name = RwSignal::new(String::new());
    let address = RwSignal::new(String::new());
    let key = RwSignal::new(new_uuid_v7());
    let saving = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    let load = move || {
        let Some(auth) = state.auth.get_untracked() else {
            return;
        };
        if !browser_is_online() {
            status.set("Sambungkan perangkat untuk membuka daftar outlet.".into());
            return;
        }
        spawn_local(async move {
            match api::send_json::<(), Vec<GrowthOutlet>>("GET", OUTLETS, Some(&auth.token), None)
                .await
            {
                Ok(items) => {
                    let _ = outlets.try_update(|outlets| {
                        for item in items {
                            if !outlets.iter().any(|outlet| outlet.id == item.id) {
                                outlets.push(item);
                            }
                        }
                    });
                    let _ = status.try_set(String::new());
                }
                Err(error) => {
                    let _ = status.try_set(error.display_message());
                }
            }
        });
    };
    Effect::new(move |_| load());
    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        if saving.get_untracked() || !browser_is_online() {
            return;
        }
        let Some(auth) = state.auth.get_untracked() else {
            return;
        };
        let data = CreateGrowthOutlet {
            idempotency_key: key.get_untracked(),
            name: name.get_untracked(),
            address: Some(address.get_untracked()),
        };
        saving.set(true);
        status.set(String::new());
        spawn_local(async move {
            match api::send_json::<_, GrowthOutlet>("POST", OUTLETS, Some(&auth.token), Some(&data))
                .await
            {
                Ok(outlet) => {
                    let _ = selected.try_set(outlet.id.clone());
                    let _ = status.try_set(format!(
                        "Outlet {} tersimpan. Pilih staf untuk outlet ini.",
                        outlet.name
                    ));
                    let _ = outlets.try_update(|outlets| {
                        if !outlets.iter().any(|item| item.id == outlet.id) {
                            outlets.push(outlet);
                        }
                    });
                    let _ = name.try_set(String::new());
                    let _ = address.try_set(String::new());
                    let _ = key.try_set(new_uuid_v7());
                }
                Err(error) => {
                    let _ = status.try_set(error.display_message());
                }
            }
            let _ = saving.try_set(false);
        });
    };
    view! {
        <section class="max-w-xl space-y-3 rounded-xl border border-slate-200 bg-white p-4">
            <header class="flex flex-wrap items-center justify-between gap-2">
                <h2 class="font-bold">"Outlet usaha"</h2>
                <button type="button" class="min-h-11 rounded-lg border border-slate-300 px-3 text-sm font-semibold"
                    on:click=move |_|load()>"Muat ulang outlet"</button>
            </header>
            <ul class="flex flex-wrap gap-x-4 gap-y-1 text-sm text-slate-700">
                {move ||outlets.get().into_iter().map(|outlet|view! {<li>{outlet.name}</li>}).collect_view()}
            </ul>
            <form class="grid gap-3 text-sm" on:submit=submit>
                <label class="grid gap-1">"Nama outlet baru"
                    <input required maxlength="80" class="min-h-11 rounded-lg border border-slate-300 px-3"
                        prop:value=move ||name.get() on:input=move |event|{
                            name.set(event_target_value(&event)); key.set(new_uuid_v7());
                        }/>
                </label>
                <label class="grid gap-1">"Alamat (opsional)"
                    <input maxlength="240" class="min-h-11 rounded-lg border border-slate-300 px-3"
                        prop:value=move ||address.get() on:input=move |event|{
                            address.set(event_target_value(&event)); key.set(new_uuid_v7());
                        }/>
                </label>
                <button type="submit" disabled=move ||saving.get()
                    class="min-h-11 rounded-lg bg-teal-700 px-3 font-semibold text-white disabled:opacity-50">
                    "Tambah outlet"
                </button>
            </form>
            <p role="status" class="text-sm text-slate-700" data-testid="outlet-setup-status">{move ||status.get()}</p>
        </section>
    }
}
