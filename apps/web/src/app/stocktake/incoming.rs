use super::*;
use crate::app::catalog_bulk::{files, scan_photo};
use crate::app::vision;
use newsystem_pos_shared_types::VisionTask;
use newsystem_pos_shared_types::{ProductDto, StockAdjustmentRequest};

fn identify(text: &str, products: &[ProductDto]) -> Option<String> {
    let mut found = products.iter().filter(|p| {
        p.active
            && !p.is_service
            && text.lines().any(|line| {
                let label = line.split_whitespace().collect::<Vec<_>>().join(" ");
                !label.is_empty()
                    && [
                        Some(&p.name),
                        Some(&p.sku),
                        p.item_code.as_ref(),
                        p.barcode.as_ref(),
                    ]
                    .into_iter()
                    .flatten()
                    .any(|s| s.eq_ignore_ascii_case(&label))
            })
    });
    let first = found.next()?;
    found.next().is_none().then(|| first.id.clone())
}

fn amount(text: &str) -> Option<String> {
    let mut values = text.lines().filter_map(|line| {
        let mut fields = line.split([' ', ':', '=']).filter(|s| !s.is_empty());
        if !matches!(
            fields.next()?.to_ascii_lowercase().as_str(),
            "qty" | "jumlah" | "kuantitas"
        ) {
            return None;
        }
        let n = fields.next()?;
        parse_stocktake_quantity(n).filter(|q| *q > 0 && *q <= 1_000_000_000)?;
        fields.next().is_none().then(|| n.to_owned())
    });
    let first = values.next()?;
    values.next().is_none().then_some(first)
}

#[component]
pub(super) fn Incoming(app: AppState) -> impl IntoView {
    let busy = RwSignal::new(false);
    let enabled = RwSignal::new(false);
    let key = RwSignal::new(String::new());
    let selected = RwSignal::new(String::new());
    let qty = RwSignal::new(String::new());
    let status = RwSignal::new(String::new());
    let item = move || {
        app.products.with(|ps| {
            ps.iter()
                .find(|p| p.active && !p.is_service && p.id == selected.get())
                .cloned()
        })
    };
    let count =
        move || parse_stocktake_quantity(&qty.get()).filter(|v| *v > 0 && *v <= 1_000_000_000);
    view! {
    <details class="rounded-xl border bg-white p-3 space-y-3 text-sm">
    <summary class="cursor-pointer font-semibold">"Foto barang masuk tanpa nota"</summary>
    <p>"Foto satu jenis barang. Cocokkan nama atau kode dan jumlah. Stok masuk memakai harga modal di katalog. Jangan catat lagi lewat nota."</p>
    <fieldset class="grid gap-2" disabled=move ||busy.get()>
    <vision::VisionChoice enabled=enabled busy=busy />
    <label class="grid gap-1">"Foto label barang"<input type="file" accept="image/jpeg,image/png,image/webp" on:change=move |e|{
    let Some(file)=files(&e).and_then(|f|f.get(0))else{return};
    event_target::<web_sys::HtmlInputElement>(&e).set_value("");
    key.set(String::new());busy.set(true);status.set("Membaca label…".into());
    spawn_local(async move{
    if enabled.get_untracked(){
        if let Some(row)=vision::scan(app,&file,VisionTask::Stock).await.and_then(|v|v.items.into_iter().next()){
            if busy.try_set(false).is_some(){return}
            let id=app.products.with_untracked(|ps|identify(&format!("{}\n{}",row.name,row.code.unwrap_or_default()),ps));
            status.set(format!("Saran Agnes · {}. Periksa barang dan jumlah.",row.name));
            selected.set(id.unwrap_or_default());
            qty.set(row.quantity.unwrap_or_default());
            key.set(new_uuid_v7());
            return
        }
    }
    let result=scan_photo(file).await;
    if busy.try_set(false).is_some(){return}
    match result{
    Ok(text)=>{
    let id=app.products.with_untracked(|ps|identify(&text,ps));
    status.set(if id.is_some(){"Periksa barang dan jumlah yang datang."}else{"Label belum cocok dengan satu produk. Pilih barang di bawah."}.into());
    selected.set(id.unwrap_or_default());qty.set(amount(&text).unwrap_or_default());key.set(new_uuid_v7());
    },
    Err(error)=>status.set(error)
    }
    });
    }/></label>
    <p role="status">{move ||status.get()}</p>
    <Show when=move ||key.with(|k|!k.is_empty())>
    <label class="grid gap-1">"Barang diterima"<select class="border p-2 rounded-lg min-w-0" prop:value=move ||selected.get() on:change=move |e|selected.set(event_target_value(&e))>
    <option value="">"Pilih barang"</option>
    {move ||app.products.get().into_iter().filter(|p|p.active&&!p.is_service).map(|p|view!{<option selected=selected.get_untracked()==p.id value=p.id>{format!("{} · {}",p.sku,p.name)}</option>}).collect_view()}
    </select></label>
    <label class="grid gap-1">"Jumlah masuk"<input class="border p-2 rounded-lg" inputmode="decimal" maxlength="14" prop:value=move ||qty.get() on:input=move |e|qty.set(event_target_value(&e))/></label>
    {move ||item().zip(count()).map(|(p,n)|format!("Stok {} + {} → {} {}",QuantityMilli(p.stock_milli).format_display(),QuantityMilli(n).format_display(),QuantityMilli(p.stock_milli.saturating_add(n)).format_display(),p.unit))}
    <button type="button" class="bg-teal-800 text-white p-3 rounded-lg" disabled=move ||count().is_none()||item().is_none() on:click=move |_|{
    let (Some(auth),Some(p),Some(n))=(app.auth.get_untracked(),item(),count())else{return};
    if busy.get_untracked()||key.get_untracked().is_empty(){return}
    let req=StockAdjustmentRequest{idempotency_key:key.get_untracked(),product_id:p.id,delta_milli:n,reason:"Kulakan tanpa nota · foto label".into(),unit_cost_idr:None};
    busy.set(true);
    spawn_local(async move{
    let result=api::adjust_stock(&auth.token,&req).await;
    if busy.try_set(false).is_some(){return}
    match result{
    Ok(resp)=>{
    key.set(String::new());
    status.set(format!("Stok {} sekarang {} {}",p.name,QuantityMilli(resp.stock.stock_milli).format_display(),p.unit));
    refresh_cloud_views(app,auth);
    },
    Err(e)=>status.set(e.display_message())
    }
    });
    }>"Konfirmasi tambah stok"</button>
    </Show>
    </fieldset></details>
    }
}
