mod api;
mod app;
mod i18n;

use leptos::prelude::*;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

#[wasm_bindgen(start)]
pub fn start_app() {
    console_error_panic_hook::set_once();
    let doc = document();
    if let Some(el) = doc.get_element_by_id("newsystem-pos-root") {
        let html_el: web_sys::HtmlElement = el.unchecked_into();
        html_el.set_inner_html("");
        leptos::mount::mount_to(html_el, || view! { <app::App /> }).forget();
    } else {
        leptos::mount::mount_to_body(|| view! { <app::App /> });
    }
}
