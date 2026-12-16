use leptos::prelude::*;
use newsystem_pos_domain::{
    parse_stocktake_quantity, MAX_PURCHASE_LINES, MAX_PURCHASE_UNIT_COST_IDR,
};
use newsystem_pos_shared_types::{
    MatchPurchaseCodes, MoneyIdr, PurchaseCodeMatch, QuantityMilli, SupplierProductCode,
};
use wasm_bindgen_futures::spawn_local;

use crate::api;

use super::{AppState, DraftLine, BUTTON, FIELD};
use crate::app::catalog_bulk::{files, rupiah, scan_photo};

const CODES: &str = "/api/v1/inventory/supplier-product-codes";

fn receipt_line(line: &str) -> Option<(&str, &str, i64)> {
    let mut tokens = line
        .split_whitespace()
        .filter(|token| !token.eq_ignore_ascii_case("rp"));
    let code = tokens.next()?;
    let tail: Vec<_> = tokens.collect();
    if code.len() > 80
        || matches!(
            code.to_ascii_lowercase().as_str(),
            "total" | "subtotal" | "diskon" | "pajak" | "kembali"
        )
    {
        return None;
    }
    let (quantity, price, line_total) = match tail.as_slice() {
        [quantity, price] => (*quantity, *price, None),
        [.., quantity, "x" | "X" | "×", price] => (*quantity, *price, None),
        [.., quantity, "x" | "X" | "×", price, total] => (*quantity, *price, Some(*total)),
        [.., quantity, price, total] => (*quantity, *price, Some(*total)),
        _ => return None,
    };
    let qty = QuantityMilli(parse_stocktake_quantity(quantity)?);
    let unit_price = rupiah(price)?;
    if let Some(total) = line_total {
        if qty.line_total(MoneyIdr(unit_price)).ok()? != MoneyIdr(rupiah(total)?) {
            return None;
        }
    }
    (unit_price <= MAX_PURCHASE_UNIT_COST_IDR).then_some((code, quantity, unit_price))
}

#[component]
pub(super) fn ReceiptCapture(
    app: AppState,
    supplier: RwSignal<String>,
    rows: RwSignal<Vec<DraftLine>>,
    scanned: RwSignal<bool>,
    reading: RwSignal<bool>,
) -> impl IntoView {
    let raw = RwSignal::new(String::new());
    let status = RwSignal::new(String::new());
    view! {
        <details class="space-y-2 rounded-lg border border-slate-200 p-3">
            <summary class="cursor-pointer text-sm font-semibold">"Baca foto nota pemasok"</summary>
            <p class="text-sm text-slate-700">"Pilih pemasok dulu. Hasil foto akan mengisi ulang draf. Periksa tiap kode, jumlah, dan harga satuan sebelum menerima stok. Contoh baris pada nota adalah PIPA-12 2 x 35.000."</p>
            <label class="grid gap-1 text-sm">"Foto nota"
                <input type="file" accept="image/jpeg,image/png,image/webp"
                    disabled=move || supplier.with(|id| id.is_empty()) || reading.get()
                    on:change=move |event| {
                        let Some(photo) = files(&event).and_then(|list| list.get(0)) else { return };
                        let Some(auth) = app.auth.get_untracked() else { return };
                        let supplier_id = supplier.get_untracked();
                        reading.set(true);
                        status.set("Membaca nota di perangkat…".into());
                        spawn_local(async move {
                            let result = async {
                                let text = scan_photo(photo).await?;
                                let _ = raw.try_set(text.clone());
                                let lines: Vec<_> = text.lines().filter_map(receipt_line).collect();
                                if !(1..=MAX_PURCHASE_LINES).contains(&lines.len()) {
                                    return Err("Periksa teks hasil OCR dan isi barang secara manual. Satu draf memuat hingga 20 baris.".into());
                                }
                                let codes = lines.iter().map(|(code,_,_)| (*code).to_owned()).collect();
                                let matches: Vec<PurchaseCodeMatch> = api::send_json("POST", &format!("{CODES}/match"), Some(&auth.token),
                                    Some(&MatchPurchaseCodes { supplier_id, codes })).await.map_err(|error| error.display_message())?;
                                if rows.try_get_untracked().is_none() {
                                    return Ok(());
                                }
                                let mut needs_selection = 0;
                                let draft = lines.into_iter().map(|(code, quantity, price)| {
                                    let mut candidates = matches.iter().filter(|item| item.code == code);
                                    let first = candidates.next();
                                    let product = first.filter(|_| candidates.next().is_none());
                                    let mut draft = DraftLine::new();
                                    draft.source_code = Some(code.to_owned());
                                    draft.quantity.set(quantity.to_owned());
                                    draft.cost.set(price.to_string());
                                    if let Some(product) = product {
                                        draft.product_id.set(product.product_id.clone());
                                    } else {
                                        needs_selection += 1;
                                    }
                                    draft
                                }).collect();
                                rows.set(draft);
                                scanned.set(true);
                                status.set(format!("Bandingkan dengan nota asli dan tambahkan baris yang terlewat. {needs_selection} baris perlu dipilih produknya."));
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
        </details>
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
