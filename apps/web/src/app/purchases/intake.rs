use leptos::prelude::*;
use newsystem_pos_domain::{
    parse_stocktake_quantity, MAX_PURCHASE_LINES, MAX_PURCHASE_UNIT_COST_IDR,
};
use newsystem_pos_shared_types::{
    MatchPurchaseCodes, MoneyIdr, PurchaseCodeMatch, QuantityMilli, SupplierProductCode,
};
use wasm_bindgen_futures::spawn_local;

use crate::{api, app::vision};
use newsystem_pos_shared_types::{VisionItem, VisionTask};

use super::{AppState, DraftLine, BUTTON, FIELD};
use crate::app::catalog_bulk::{files, rupiah, scan_photo};

const CODES: &str = "/api/v1/inventory/supplier-product-codes";

fn receipt_line(line: &str) -> Option<(String, &str, i64)> {
    let tokens: Vec<_> = line
        .split_whitespace()
        .filter(|t| !t.eq_ignore_ascii_case("rp"))
        .collect();
    if matches!(
        tokens.first()?.to_ascii_lowercase().as_str(),
        "total" | "subtotal" | "diskon" | "pajak" | "kembali" | "tunai" | "bayar"
    ) {
        return None;
    }
    for total in [true, false] {
        let n = tokens.len();
        if n < 3 + usize::from(total) {
            continue;
        }
        let price_index = n - 1 - usize::from(total);
        let Some(price) = rupiah(tokens[price_index]).filter(|v| *v <= MAX_PURCHASE_UNIT_COST_IDR)
        else {
            continue;
        };
        let mut q = price_index - 1;
        if matches!(
            tokens[q].to_ascii_lowercase().as_str(),
            "x" | "×" | "pcs" | "unit" | "kg" | "sak" | "dus" | "botol"
        ) {
            q -= 1;
        }
        if q == 0 {
            continue;
        }
        let Some(qty) = parse_stocktake_quantity(tokens[q]).filter(|v| *v > 0) else {
            continue;
        };
        if total
            && QuantityMilli(qty).line_total(MoneyIdr(price)).ok()
                != rupiah(tokens[n - 1]).map(MoneyIdr)
        {
            return None;
        }
        let name = tokens[..q].join(" ");
        if name.len() <= 150 && tokens[0].len() <= 80 {
            return Some((name, tokens[q], price));
        }
    }
    None
}

#[component]
pub(super) fn ReceiptCapture(
    app: AppState,
    supplier: RwSignal<String>,
    rows: RwSignal<Vec<DraftLine>>,
    scanned: RwSignal<bool>,
    reading: RwSignal<bool>,
) -> impl IntoView {
    let enabled = RwSignal::new(false);
    let raw = RwSignal::new(String::new());
    let status = RwSignal::new(String::new());
    view! {
        <section class="space-y-2 rounded-lg border border-teal-200 bg-teal-50 p-3">
            <strong class="text-sm">"Foto nota kulakan"</strong>
            <p class="text-sm text-slate-700">"Foto nota mengganti isi draf. Contoh baris yang bisa dibaca “Beras Premium 2 x 35.000”."</p>
            <vision::VisionChoice enabled=enabled busy=reading />
            <label class="grid gap-1 text-sm">"Foto nota"
                <input type="file" accept="image/jpeg,image/png,image/webp"
                    disabled=move || supplier.with(|id| id.is_empty()) || reading.get()
                    on:change=move |event| {
                        let Some(photo) = files(&event).and_then(|list| list.get(0)) else { return };
                        event_target::<web_sys::HtmlInputElement>(&event).set_value("");
                        let Some(auth) = app.auth.get_untracked() else { return };
                        let supplier_id = supplier.get_untracked();
                        reading.set(true);
                        status.set("Membaca nota…".into());
                        raw.set(String::new());
                        spawn_local(async move {
                            let result = async {
                                let response=if enabled.get_untracked(){vision::scan(app,&photo,VisionTask::Receipt).await}else{None};
                                let source=if response.is_some(){"Agnes AI"}else{"OCR lokal"};
                                let lines:Vec<VisionItem>=if let Some(response)=response{
                                    response.items
                                }else{
                                    let text=scan_photo(photo).await?;
                                    let _=raw.try_set(text.clone());
                                    text.lines().filter_map(receipt_line).map(|(name,q,p)|VisionItem{
                                        code:name.split_whitespace().next().map(str::to_owned),
                                        name,quantity:Some(q.into()),price:Some(p)
                                    }).collect()
                                };
                                if !(1..=MAX_PURCHASE_LINES).contains(&lines.len()) {
                                    return Err("Periksa teks hasil OCR dan isi barang secara manual. Satu draf memuat hingga 20 baris.".into());
                                }
                                let codes:Vec<_>=lines.iter().filter_map(|r|r.code.clone()).collect();
                                let matches: Vec<PurchaseCodeMatch> = if codes.is_empty(){vec![]}else{api::send_json("POST", &format!("{CODES}/match"), Some(&auth.token),
                                    Some(&MatchPurchaseCodes { supplier_id, codes })).await.map_err(|error| error.display_message())?};
                                if rows.try_get_untracked().is_none() {
                                    return Ok(());
                                }
                                let mut needs_selection = 0;
                                let draft = lines.into_iter().map(|row| {
                                    let code=row.name;
                                    let key=row.code.as_deref().unwrap_or_default();
                                    let mut candidates = matches.iter().filter(|item| item.code == key);
                                    let first = candidates.next();
                                    let product = app.products.with_untracked(|ps|{
                                        let mut names=ps.iter().filter(|p|p.active&&!p.is_service&&p.name.split_whitespace().collect::<Vec<_>>().join(" ").eq_ignore_ascii_case(&code));
                                        let named=names.next();
                                        if candidates.next().is_some() || names.next().is_some(){return None}
                                        match(first,named){
                                          (Some(a),Some(b)) if a.product_id!=b.id=>None,
                                          (Some(a),_)=>ps.iter().find(|p|p.active&&!p.is_service&&p.id==a.product_id).map(|p|p.id.clone()),
                                          (_,b)=>b.map(|p|p.id.clone())
                                        }
                                    });
                                    let mut draft = DraftLine::new();
                                    draft.source_code = Some(if key.is_empty()||code.starts_with(key){code}else{format!("{key} · {code}")});
                                    draft.quantity.set(row.quantity.unwrap_or_default());
                                    draft.cost.set(row.price.map(|v|v.to_string()).unwrap_or_default());
                                    if let Some(product) = product {
                                        draft.product_id.set(product);
                                    } else {
                                        needs_selection += 1;
                                    }
                                    draft
                                }).collect();
                                rows.set(draft);
                                scanned.set(true);
                                status.set(format!("{source} · Bandingkan dengan nota asli dan tambahkan baris yang terlewat. {needs_selection} baris perlu dipilih produknya."));
                                Ok(())
                            }.await;
                            if let Err(error) = result { let _ = status.try_set(error); }
                            let _ = reading.try_set(false);
                        });
                    } />
            </label>
            <p role="status" class="text-sm">{move || status.get()}</p>
            <Show when=move || raw.with(|value| !value.is_empty())>
                <details class="text-sm">
                    <summary class="cursor-pointer">"Teks yang terbaca"</summary>
                    <pre class="max-h-40 overflow-auto whitespace-pre-wrap break-words">{move || raw.get()}</pre>
                </details>
            </Show>
        </section>
    }
}

#[component]
pub(super) fn SupplierCodeEditor(app: AppState, supplier: RwSignal<String>) -> impl IntoView {
    let code = RwSignal::new(String::new());
    let product = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let message = RwSignal::new(String::new());
    view! {
        <details class="space-y-2 rounded-lg border border-slate-200 p-3">
            <summary class="cursor-pointer text-sm font-semibold">"Hubungkan kode barang pemasok"</summary>
            <p class="text-sm text-slate-700">"Kode ini berlaku untuk pemasok yang dipilih. Jika kode sudah digunakan, penyimpanan ini mengganti padanannya."</p>
            <label class="grid gap-1 text-sm">"Kode dari pemasok"
                <input class=FIELD maxlength="80" prop:value=move || code.get()
                    on:input=move |event| code.set(event_target_value(&event)) />
            </label>
            <label for="supplier-code-product" class="grid gap-1 text-sm">"Padanan produk"
                <select id="supplier-code-product" class=FIELD prop:value=move || product.get()
                    on:change=move |event| product.set(event_target_value(&event))>
                    <option value="">"Pilih produk"</option>
                    {move || app.products.get().into_iter().filter(|item| item.active).map(|item| view! {
                        <option value=item.id>{format!("{} · {}",item.sku,item.name)}</option>
                    }).collect_view()}
                </select>
            </label>
            <button type="button" class=BUTTON disabled=move || busy.get() || supplier.with(|id| id.is_empty())
                || code.with(|value| value.trim().is_empty()) || product.with(|id| id.is_empty())
                on:click=move |_| {
                    if busy.get_untracked() { return; }
                    let Some(auth) = app.auth.get_untracked() else { return; };
                    let mapping = SupplierProductCode {
                        supplier_id: supplier.get_untracked(),
                        supplier_sku: code.get_untracked(),
                        product_id: product.get_untracked(),
                    };
                    busy.set(true);
                    spawn_local(async move {
                        let result = api::send_json::<_, SupplierProductCode>("PUT", CODES, Some(&auth.token), Some(&mapping)).await;
                        let _ = message.try_set(match result {
                            Ok(_) => "Padanan kode pemasok tersimpan.".into(),
                            Err(error) => error.display_message(),
                        });
                        let _ = busy.try_set(false);
                    });
                }>"Simpan padanan kode"</button>
            <p role="status" class="text-sm">{move || message.get()}</p>
        </details>
    }
}
