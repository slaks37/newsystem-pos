use leptos::prelude::*;
use newsystem_pos_shared_types::{new_uuid_v7, CreateProductRequest, MoneyIdr};
use serde::Deserialize;
use std::collections::HashSet;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{File, FileList, HtmlInputElement};

use super::{browser_is_online, refresh_cloud_views, AppState};
use crate::api;

const BUTTON: &str = "min-h-11 rounded-lg border border-slate-300 bg-white px-3 text-sm font-semibold disabled:opacity-50";
const HEADERS: &str = "sku,nama,harga,kategori,merek,kode_barang,barcode,satuan,hpp";
const LIMIT: usize = 60;

#[derive(Deserialize)]
struct Row {
    sku: String,
    nama: String,
    harga: i64,
    #[serde(default)]
    kategori: String,
    #[serde(default)]
    merek: String,
    #[serde(default)]
    kode_barang: String,
    #[serde(default)]
    barcode: String,
    #[serde(default)]
    satuan: String,
    #[serde(default)]
    hpp: Option<i64>,
}

pub(super) fn files(event: &web_sys::Event) -> Option<FileList> {
    event.target()?.dyn_into::<HtmlInputElement>().ok()?.files()
}

fn browser_task(
    method: &str,
    value: &JsValue,
) -> impl std::future::Future<Output = Result<JsValue, String>> {
    let promise = (|| {
        let window = web_sys::window().ok_or("Browser tidak tersedia")?;
        let function = js_sys::Reflect::get(&window, &JsValue::from_str(method))
            .ok()
            .and_then(|value| value.dyn_into::<js_sys::Function>().ok())
            .ok_or("Fitur impor belum tersedia")?;
        function
            .call1(&window, value)
            .ok()
            .and_then(|value| value.dyn_into::<js_sys::Promise>().ok())
            .ok_or("Fitur impor gagal dimulai")
    })();
    async move {
        JsFuture::from(promise?).await.map_err(|error| {
            js_sys::Reflect::get(&error, &JsValue::from_str("message"))
                .ok()
                .and_then(|value| value.as_string())
                .unwrap_or_else(|| "Berkas tidak dapat dibaca.".into())
        })
    }
}

pub(super) async fn scan_photo(photo: File) -> Result<String, String> {
    browser_task("readPosImage", &photo)
        .await?
        .as_string()
        .ok_or_else(|| "OCR tidak menghasilkan teks".into())
}

fn names_to_csv(names: impl Iterator<Item = String>) -> String {
    suggested_csv(names.map(|name| {
        let stem = name
            .rsplit_once('.')
            .filter(|(_, ext)| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "jpg" | "jpeg" | "png" | "webp"
                )
            })
            .map_or(name.as_str(), |(stem, _)| stem);
        (stem.replace(['_', '–'], " "), None)
    }))
}

pub(super) fn rupiah(raw: &str) -> Option<i64> {
    let cleaned = raw
        .trim()
        .trim_start_matches("Rp")
        .trim_start_matches("rp")
        .trim();
    let cleaned = cleaned.strip_suffix(",00").unwrap_or(cleaned);
    let groups: Vec<_> = cleaned.split('.').collect();
    if groups
        .iter()
        .any(|part| part.is_empty() || !part.bytes().all(|ch| ch.is_ascii_digit()))
        || (groups.len() > 1 && (groups[0].len() > 3 || groups[1..].iter().any(|p| p.len() != 3)))
    {
        return None;
    }
    groups.concat().parse().ok()
}

fn quotes(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

fn suggested_csv(items: impl Iterator<Item = (String, Option<i64>)>) -> String {
    let mut text = HEADERS.to_string();
    let batch = new_uuid_v7();
    for (index, (name, price)) in items.take(LIMIT).enumerate() {
        text.push_str(&format!(
            "\n{}-{},{},{},,,,,,",
            &batch[24..],
            index + 1,
            quotes(name.trim()),
            price.map(|amount| amount.to_string()).unwrap_or_default()
        ));
    }
    text
}

fn catalog_from_photo(raw: &str) -> String {
    suggested_csv(raw.lines().filter_map(|line| {
        let (name, amount) = line.trim().rsplit_once(char::is_whitespace)?;
        let label = name.trim().trim_end_matches(['.', ':', '-', ' ']);
        let price = rupiah(amount)?;
        if label.chars().any(char::is_alphabetic) && price >= 100 {
            Some((label.trim_end_matches("Rp").trim().to_owned(), Some(price)))
        } else {
            None
        }
    }))
}

fn parse(content: &str, default_unit: &str) -> Result<Vec<CreateProductRequest>, String> {
    if content.len() > 96_000 {
        return Err("Berkas maksimal 96 KB.".into());
    }
    let content = content.trim_start_matches('\u{feff}');
    let delimiter = if content
        .lines()
        .next()
        .is_some_and(|head| head.contains(';') && !head.contains(','))
    {
        b';'
    } else {
        b','
    };
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .trim(csv::Trim::All)
        .from_reader(content.as_bytes());
    let mut skus = HashSet::new();
    let mut rows = Vec::new();
    for (index, row) in reader.deserialize::<Row>().enumerate() {
        if index >= LIMIT {
            return Err(format!("Maksimal {LIMIT} baris per impor."));
        }
        let row = row.map_err(|_| {
            format!(
                "Periksa kolom dan harga Rupiah bulat di baris {}.",
                index + 2
            )
        })?;
        if row.sku.is_empty()
            || row.nama.is_empty()
            || !skus.insert(row.sku.to_uppercase())
            || !(0..=1_000_000_000_000).contains(&row.harga)
            || row
                .hpp
                .is_some_and(|cost| !(0..=1_000_000_000_000).contains(&cost))
        {
            return Err(format!(
                "Periksa SKU unik, nama dan angka pada baris {}.",
                index + 2
            ));
        }
        let optional = |value: String| (!value.is_empty()).then_some(value);
        rows.push(CreateProductRequest {
            is_service: false,
            idempotency_key: new_uuid_v7(),
            sku: row.sku,
            name: row.nama,
            price_idr: row.harga,
            brand: optional(row.merek),
            item_code: optional(row.kode_barang),
            barcode: optional(row.barcode),
            category: row.kategori,
            unit: optional(row.satuan).unwrap_or_else(|| default_unit.to_owned()),
            cost_idr: row.hpp.unwrap_or(0),
            opening_stock_milli: 0,
            min_stock_milli: 0,
        });
    }
    if rows.is_empty() {
        return Err("Belum ada baris katalog untuk diperiksa.".into());
    }
    Ok(rows)
}

#[component]
pub(super) fn CatalogBulk() -> impl IntoView {
    let app = expect_context::<AppState>();
    let csv = RwSignal::new(HEADERS.to_owned());
    let drafts = RwSignal::new(Vec::<CreateProductRequest>::new());
    let busy = RwSignal::new(false);
    let drive_ready = RwSignal::new(false);
    let status = RwSignal::new(String::new());

    view! {
        <details class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
            <summary class="cursor-pointer font-bold">"Impor katalog, menu, atau layanan"</summary>
            <p class="text-sm text-slate-700">"Gunakan CSV atau baca foto di perangkat. Periksa SKU, nama dan harga sebelum menyimpan. Stok awal dicatat melalui penerimaan atau penyesuaian stok."</p>
            <label class="grid gap-1 text-sm">"Berkas CSV"
                <input type="file" accept=".csv,text/csv" disabled=move || busy.get() on:change=move |event| {
                    let Some(file) = files(&event).and_then(|list| list.get(0)) else { return };
                    if file.size() > 96_000.0 { status.set("Berkas maksimal 96 KB.".into()); return; }
                    busy.set(true);
                    spawn_local(async move {
                        if let Ok(value) = JsFuture::from(file.text()).await {
                            csv.set(value.as_string().unwrap_or_default());
                            drafts.set(Vec::new());
                            status.set("CSV siap diperiksa.".into());
                        } else { status.set("Berkas tidak dapat dibaca.".into()); }
                        busy.set(false);
                    });
                } />
            </label>
            <label class="grid gap-1 text-sm">"Foto daftar menu, produk, atau layanan"
                <input type="file" accept="image/jpeg,image/png,image/webp" disabled=move || busy.get() on:change=move |event| {
                    let Some(photo) = files(&event).and_then(|list| list.get(0)) else { return };
                    busy.set(true); status.set("Membaca foto di perangkat…".into());
                    spawn_local(async move {
                        match scan_photo(photo).await {
                            Ok(text) => {
                                let prepared = catalog_from_photo(&text);
                                if !prepared.contains('\n') {
                                    status.set("Belum menemukan baris dengan nama dan harga. Perjelas foto atau isi tabel CSV.".into());
                                } else {
                                    csv.set(prepared); drafts.set(Vec::new());
                                    status.set("Hasil OCR siap diperiksa. Isi merek, kode, dan HPP sesuai kebutuhan.".into());
                                }
                            }
                            Err(error) => status.set(error),
                        }
                        busy.set(false);
                    });
                } />
            </label>
            <label class="grid gap-1 text-sm">"Foto barang berdasarkan nama file"
                <span class="text-xs text-slate-600">"Pilih foto dari perangkat, termasuk foto yang sudah diunduh dari Google Drive. Isi harga pada tiap baris."</span>
                <input type="file" multiple accept="image/jpeg,image/png,image/webp" disabled=move || busy.get() on:change=move |event| {
                    let Some(list) = files(&event) else { return };
                    if list.length() as usize > LIMIT { status.set(format!("Pilih maksimal {LIMIT} foto.")); return; }
                    csv.set(names_to_csv((0..list.length()).filter_map(|index| list.get(index)).map(|file| file.name())));
                    drafts.set(Vec::new());
                    status.set("Lengkapi harga tiap barang sebelum pratinjau.".into());
                } />
            </label>
            <div class="grid gap-2 text-sm">
                <p class="text-slate-700">"Pilih hingga 60 foto dari Google Drive. Nama file menjadi draf nama produk. Periksa nama, SKU, dan harga sebelum menyimpan." <a class="underline text-teal-800" href="/privacy#privacy-drive" target="_blank" rel="noopener">"Penggunaan data Drive"</a></p>
            </div>
            <button type="button" class=BUTTON disabled=move || busy.get() on:click=move |_| {
                busy.set(true);
                if drive_ready.get_untracked() {
                    let file_picker = browser_task("pickPosDriveNames", &JsValue::from_f64(LIMIT as f64));
                    spawn_local(async move {
                        match file_picker.await {
                            Ok(value) => {
                                let names = js_sys::Array::from(&value);
                                if names.length() > 0 {
                                    let _ = csv.try_set(names_to_csv(names.iter().filter_map(|value| value.as_string())));
                                    let _ = drafts.try_set(Vec::new());
                                    let _ = status.try_set("Lengkapi harga tiap foto pilihan dari Google Drive.".into());
                                }
                            }
                            Err(error) => { let _ = status.try_set(error); }
                        }
                        let _ = busy.try_set(false);
                    });
                } else {
                    spawn_local(async move {
                        let message = match browser_task("preparePosDrive", &JsValue::UNDEFINED).await {
                            Ok(value) if value.as_bool() == Some(true) => {
                                let _ = drive_ready.try_set(true);
                                "Google Drive siap. Buka pemilih untuk melanjutkan.".into()
                            }
                            Ok(_) => "Impor langsung belum aktif. Anda bisa memilih foto yang diunduh dari Google Drive.".into(),
                            Err(error) => error,
                        };
                        let _ = status.try_set(message);
                        let _ = busy.try_set(false);
                    });
                }
            }>{move || if drive_ready.get() { "Pilih foto di Google Drive" } else { "Siapkan Google Drive" }}</button>
            <label class="grid gap-1 text-sm">"Data CSV"
                <textarea class="w-full rounded-lg border border-slate-300 p-2 font-mono text-sm" rows="6" maxlength="96000"
                    disabled=move || busy.get() prop:value=move || csv.get()
                    on:input=move |event| {csv.set(event_target_value(&event));drafts.set(Vec::new());}></textarea>
            </label>
            <button type="button" class=BUTTON disabled=move || busy.get() on:click=move |_| {
                let unit = app.auth.get_untracked().map(|auth| auth.sector.profile().default_unit).unwrap_or("pcs");
                match parse(&csv.get_untracked(),unit) {
                    Ok(rows) => { status.set(format!("{} baris siap disimpan.",rows.len())); drafts.set(rows); }
                    Err(error) => {status.set(error);drafts.set(Vec::new());}
                }
            }>"Pratinjau katalog"</button>
            <Show when=move || !drafts.with(|rows| rows.is_empty())>
                <ul class="max-h-52 overflow-auto text-sm">
                    {move || drafts.get().into_iter().map(|row| view! {
                        <li>{format!("{} · {} · {}",row.sku,row.name,MoneyIdr(row.price_idr).format_idr())}</li>
                    }).collect_view()}
                </ul>
                <button type="button" class=BUTTON disabled=move || busy.get() on:click=move |_| {
                    let Some(auth) = app.auth.get_untracked() else { return };
                    if busy.get_untracked() || !browser_is_online() { status.set("Sambungkan perangkat untuk menyimpan katalog.".into()); return; }
                    let items = drafts.get_untracked();
                    busy.set(true);
                    spawn_local(async move {
                        let total = items.len();
                        let mut unsaved = Vec::new();
                        let mut failure = String::new();
                        for item in items {
                            if let Err(error) = api::create_product(&auth.token,&item).await {
                                if failure.is_empty() { failure = format!("{} · {}", item.sku, error.display_message()); }
                                unsaved.push(item);
                            }
                        }
                        let saved = total - unsaved.len();
                        status.set(if failure.is_empty() { format!("{saved} baris tersimpan.") } else {
                            format!("{saved} tersimpan, {} perlu diperiksa. {failure}",unsaved.len())
                        });
                        drafts.set(unsaved);
                        busy.set(false);
                        refresh_cloud_views(app,auth);
                    });
                }>"Simpan katalog"</button>
            </Show>
            <p role="status" class="text-sm">{move || status.get()}</p>
        </details>
    }
}
