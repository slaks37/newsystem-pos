use super::*;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

pub(super) async fn compress(file: web_sys::File) -> Result<String, JsValue> {
    resize(file, 480., 96000).await
}
pub(super) async fn resize(
    file: web_sys::File,
    edge: f64,
    limit: usize,
) -> Result<String, JsValue> {
    let win = web_sys::window().unwrap();
    if file.size() > 16_000_000.
        || !matches!(
            file.type_().as_str(),
            "image/jpeg" | "image/png" | "image/webp"
        )
    {
        return Err(JsValue::NULL);
    }
    let bitmap: web_sys::ImageBitmap = JsFuture::from(win.create_image_bitmap_with_blob(&file)?)
        .await?
        .dyn_into()?;
    let canvas: web_sys::HtmlCanvasElement = win
        .document()
        .unwrap()
        .create_element("canvas")?
        .dyn_into()?;
    let scale = (edge / bitmap.width().max(bitmap.height()) as f64).min(1.0);
    canvas.set_width((bitmap.width() as f64 * scale).round() as u32);
    canvas.set_height((bitmap.height() as f64 * scale).round() as u32);
    let ctx: web_sys::CanvasRenderingContext2d =
        canvas.get_context("2d")?.ok_or(JsValue::NULL)?.dyn_into()?;
    ctx.set_fill_style_str("white");
    ctx.fill_rect(0., 0., canvas.width() as f64, canvas.height() as f64);
    ctx.draw_image_with_image_bitmap_and_dw_and_dh(
        &bitmap,
        0.,
        0.,
        canvas.width() as f64,
        canvas.height() as f64,
    )?;
    bitmap.close();
    for quality in [0.8, 0.6, 0.4] {
        let url = canvas
            .to_data_url_with_type_and_encoder_options("image/jpeg", &JsValue::from_f64(quality))?;
        if let Some(data) = url
            .strip_prefix("data:image/jpeg;base64,")
            .filter(|s| s.len() <= limit)
        {
            return Ok(data.into());
        }
    }
    Err(JsValue::NULL)
}

#[component]
pub(super) fn Picture(id: String) -> impl IntoView {
    let state = expect_context::<AppState>();
    let src = RwSignal::new(None::<String>);
    if let Some(auth) = state.auth.get_untracked() {
        spawn_local(async move {
            if let Ok(Some(data)) = api::send_json::<_, Option<String>>(
                "POST",
                "/api/v1/catalog/photo",
                Some(&auth.token),
                Some(&id),
            )
            .await
            {
                src.try_set(Some(format!("data:image/jpeg;base64,{data}")));
            }
        });
    }
    move || {
        src.get()
            .map(|url| view! {<img class="menu-photo" loading="lazy" alt="" src=url/>})
    }
}

#[component]
pub(super) fn MenuBook() -> impl IntoView {
    let state = expect_context::<AppState>();
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let open = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let items = Memo::new(move |_| {
        let q = search.get().trim().to_lowercase();
        state
            .products
            .get()
            .into_iter()
            .filter(|p| {
                p.active
                    && (q.is_empty()
                        || p.name.to_lowercase().contains(&q)
                        || p.category.to_lowercase().contains(&q))
            })
            .collect::<Vec<_>>()
    });
    view! {
        <button type="button" class="rounded-xl border px-3 py-2" on:click=move |_|{
            if let Some(d)=dialog.get(){if d.show_modal().is_ok(){open.set(true);}}
        }>"Buku menu"</button>
        <dialog class="menu-book" aria-label="Buku menu" node_ref=dialog on:close=move |_|open.set(false)>
            <div class="flex items-center justify-between mb-3"><h2 class="font-bold text-xl">"Buku menu"</h2>
                <form method="dialog"><button class="rounded-xl border px-4 py-2">"Tutup"</button></form>
            </div>
            <input type="search" class="w-full rounded-xl border px-3 py-2 mb-4" aria-label="Cari menu atau kategori" placeholder="Cari menu atau kategori" on:input=move |e|search.set(event_target_value(&e))/>
            <Show when=move ||open.get()>
                <Show when=move ||items.get().is_empty()><p>"Tidak ada menu yang cocok."</p></Show>
                <div class="grid grid-cols-2 sm:grid-cols-3 gap-3">
                    <For each=move ||items.get() key=|p|(p.id.clone(),p.version,p.stock_milli) children=move |p|view!{
                        <article class="rounded-xl border p-3">
                            {p.has_photo.then(||view!{<Picture id=p.id/>})}
                            <small>{p.category}</small>
                            <h3 class="font-bold">{p.name}</h3>
                            <p>{MoneyIdr(p.price_idr).format_idr()} " / " {p.unit}</p>
                            {(!p.is_service && p.stock_milli<=0).then_some("Habis")}
                        </article>
                    }/>
                </div>
            </Show>
        </dialog>
    }
}
