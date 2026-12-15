use super::*;

pub(super) fn quantity(raw: &str) -> Option<i64> {
    let (a, b) = raw.trim().split_once('.').unwrap_or((raw.trim(), ""));
    if b.len() > 3 || !a.bytes().chain(b.bytes()).all(|v| v.is_ascii_digit()) {
        return None;
    }
    let n = format!("{a}{b:0<3}").parse::<i64>().ok()?;
    (1..=999_999_999).contains(&n).then_some(n)
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Ticket {
    id: String,
    note: String,
    lines: Vec<CartItem>,
    step: usize,
    created: String,
    #[serde(default)]
    shared: bool,
}
#[derive(Clone, serde::Deserialize)]
struct Task {
    id: String,
    note: String,
    items: String,
    step: usize,
    last_step: usize,
    created: String,
    mine: u8,
}
fn stages(code: SectorCode) -> (&'static str, &'static str, &'static [&'static str]) {
    match code {
        SectorCode::FoodBeverage => (
            "Pesanan dapur",
            "Meja / bungkus · catatan menu",
            &["Diterima", "Dimasak", "Siap disajikan", "Disajikan"],
        ),
        SectorCode::Retail => (
            "Pesanan barang",
            "No. pesanan · satuan · jadwal kirim",
            &["Penawaran", "Disiapkan", "Dikirim", "Diterima"],
        ),
        SectorCode::Minimarket => (
            "Keranjang tertunda",
            "Nomor antrean",
            &["Ditunda", "Siap dibayar"],
        ),
        SectorCode::Laundry => (
            "Proses cucian",
            "Tag tas · jumlah potong · tenggat",
            &[
                "Diterima",
                "Dicuci",
                "Dikeringkan",
                "Disetrika",
                "Dikemas",
                "Siap diambil",
            ],
        ),
        SectorCode::Carwash => (
            "Antrean kendaraan",
            "Kode kendaraan · jalur · petugas",
            &["Antre", "Dicuci", "Pemeriksaan", "Siap diserahkan"],
        ),
        SectorCode::Salon => (
            "Jadwal layanan",
            "Tanggal · jam · stylist · durasi",
            &["Dipesan", "Hadir", "Dilayani", "Selesai"],
        ),
    }
}
fn read(key: &str) -> Option<Vec<Ticket>> {
    let store = web_sys::window()?.local_storage().ok()??;
    match store.get_item(key).ok()? {
        None => Some(vec![]),
        Some(v) => serde_json::from_str(&v).ok(),
    }
}
#[component]
pub(super) fn Orders(
    note: RwSignal<String>,
    busy: RwSignal<bool>,
    cash: RwSignal<String>,
    discount: RwSignal<i64>,
    taxed: RwSignal<bool>,
    member: RwSignal<Option<CustomerMembership>>,
) -> impl IntoView {
    let app = expect_context::<AppState>();
    let a = app.auth.get_untracked().unwrap();
    let (title, hint, steps) = stages(a.sector);
    let key = StoredValue::new(format!(
        "pos:orders:v1:{}:{}:{}",
        a.merchant_id, a.outlet_id, a.user_id
    ));
    let list = RwSignal::new(read(&key.get_value()).unwrap_or_default());
    let update = move |change: &dyn Fn(&mut Vec<Ticket>)| {
        let k = key.get_value();
        let Some(mut rows) = read(&k) else {
            app.notify("Pesanan lokal tidak terbaca", true);
            return false;
        };
        change(&mut rows);
        let ok = web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|store| store.set_item(&k, &serde_json::to_string(&rows).ok()?).ok())
            .is_some();
        if ok {
            list.set(rows)
        } else {
            app.notify("Pesanan belum tersimpan. Periksa ruang perangkat.", true)
        }
        ok
    };
    let tasks = RwSignal::new(Vec::<Task>::new());
    let loading = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    let board = move |command: Option<serde_json::Value>| {
        if loading.get_untracked() {
            return;
        }
        let Some(auth) = app.auth.get_untracked() else {
            return;
        };
        let share = command
            .as_ref()
            .filter(|v| v["action"] == "share")
            .map(|v| v["id"].clone());
        loading.set(true);
        status.set("Memuat antrean…".into());
        spawn_local(async move {
            let result = api::send_json::<_, Vec<Task>>(
                if command.is_some() { "POST" } else { "GET" },
                "/api/v1/order-board",
                Some(&auth.token),
                command.as_ref(),
            )
            .await;
            if loading.try_set(false).is_some() {
                return;
            }
            match result {
                Ok(rows) => {
                    if let Some(id) = share {
                        update(&|tickets| {
                            if let Some(t) = tickets.iter_mut().find(|t| id == t.id) {
                                t.shared = true;
                            }
                        });
                    }
                    status.set(format!(
                        "{} aktif · Diperbarui {}",
                        rows.len(),
                        format_wib_timestamp(&now_utc_rfc3339())
                    ));
                    tasks.set(rows);
                }
                Err(error) => status.set(format!(
                    "{} Muat ulang untuk memastikan status.",
                    error.display_message()
                )),
            }
        });
    };
    view! {
        <details class="orders">
            <summary>{title}{move || format!(" ({})", list.with(|v|v.len()))}</summary>
            <p>"Keranjang tetap di HP ini. Bagikan catatan dan daftar item ke staf outlet bila perlu. Hindari data pribadi. Stok berkurang saat bayar."</p>
            <input class="border rounded-lg w-full p-2" aria-label=hint placeholder=hint maxlength="120" prop:value=move ||note.get() on:input=move |e|note.set(event_target_value(&e)) />
            <button disabled=move ||busy.get() || app.cart.with(|v|v.is_empty()) || note.with(|n|n.trim().is_empty()) on:click=move |_|{
                if discount.get_untracked()!=0 || taxed.get_untracked() || member.get_untracked().is_some() || !cash.get_untracked().is_empty(){
                    app.notify("Simpan sebelum mengisi diskon, pajak, anggota atau pembayaran.",true);return;
                }
                let ticket=Ticket{shared:false,id:new_uuid_v7(),note:note.get_untracked(),lines:app.cart.get_untracked(),step:0,created:now_utc_rfc3339()};
                if update(&|rows|rows.push(ticket.clone())){app.cart.set(vec![]);note.set(String::new());}
            }>"Simpan keranjang"</button>
            {move ||list.get().into_iter().map(|t|{
                let step=t.step.min(steps.len()-1);
                let next_id=t.id.clone();
                let shared=t.shared;
                let id=t.id.clone();
                let text=t.lines.iter().map(|l|format!("{} {} {}",QuantityMilli(l.quantity_milli).format_display(),l.unit,l.name)).collect::<Vec<_>>().join(" · ");
                let payload=serde_json::json!({"action":"share","id":t.id,"note":t.note,"items":text,"step":step,"last_step":steps.len()-1});
                view!{
                    <div class="ticket">
                        <b>{t.note.clone()}" · "{if shared {"Dibagikan ke tim"}else{steps[step]}}</b>
                        <p>{format_wib_timestamp(&t.created)}</p><p>{text}</p>
                        {steps.get(step+1).filter(|_|!shared).map(|name|view!{
                            <button disabled=move ||loading.get() on:click=move |_|{update(&|v|if let Some(r)=v.iter_mut().find(|r|r.id==next_id){r.step=step+1;});}>{format!("→ {name}")}</button>
                        })}
                        {(!shared).then(||view!{<button disabled=move ||loading.get() on:click=move |_|board(Some(payload.clone()))>"Bagikan ke tim"</button>})}
                        <button disabled=move ||busy.get()||loading.get() on:click=move |_|{
                            if !app.cart.get_untracked().is_empty()|| !note.get_untracked().is_empty()||discount.get_untracked()!=0||taxed.get_untracked()||member.get_untracked().is_some()||!cash.get_untracked().is_empty(){app.notify("Kosongkan keranjang aktif beserta catatan dan pembayaran dulu.",true);return;}
                            let mut lines=t.lines.clone();
                            let products=app.products.get_untracked();
                            for l in &mut lines{
                                let Some(p)=products.iter().find(|p|p.id==l.product_id&&p.active) else{app.notify("Periksa katalog, produk tidak tersedia",true);return};
                                l.unit_price_idr=p.price_idr;l.unit_cost_idr=p.cost_idr;
                            }
                            if !read(&key.get_value()).is_some_and(|v|v.iter().any(|r|r.id==id)){app.notify("Pesanan sudah dibuka",true);return;}
                            if update(&|rows|rows.retain(|r|r.id!=id)){
                                note.set(t.note.clone());app.cart.set(lines);
                                app.notify("Dipindahkan ke keranjang dengan harga terkini. Simpan lagi sebelum menutup.",false);
                            }
                        }>"Pindah ke kasir"</button>
                    </div>
                }
            }).collect_view()}
            <section class="outlet-board">
                <strong>"Antrean tim"</strong>
                <button disabled=move ||loading.get() on:click=move |_|board(None)>"Muat ulang"</button>
                <p role="status">{move ||status.get()}</p>
                <p>"Muat ulang untuk melihat perubahan dari HP lain. Arsip hanya menutup tugas tim. Pembayaran tetap di kasir asal."</p>
                {move ||tasks.get().into_iter().map(|row|{
                    let advance=serde_json::json!({"action":"advance","id":row.id,"step":row.step});
                    let archive=serde_json::json!({"action":"archive","id":row.id,"step":row.step});
                    let current=steps.get(row.step).copied().unwrap_or("Periksa tahap");
                    view!{
                        <article>
                            <b>{row.note}</b><p>{format_wib_timestamp(&row.created)}</p>
                            <p>{row.items}</p>
                            <strong>{current}</strong>
                            {steps.get(row.step+1).filter(|_|row.step<row.last_step).map(|next| view!{
                                <button disabled=move ||loading.get() on:click=move |_|board(Some(advance.clone()))>{format!("→ {next}")}</button>
                            })}
                            {(row.step==row.last_step || row.mine==1).then(||view!{
                                <button disabled=move ||loading.get() on:click=move |_|{
                                    if web_sys::window().is_some_and(|w|w.confirm_with_message("Arsipkan tugas untuk seluruh tim? Keranjang dan pembayaran tidak berubah.").unwrap_or(false)){board(Some(archive.clone()));}
                                }>"Arsipkan"</button>
                            })}
                        </article>
                    }
                }).collect_view()}
            </section>
        </details>
    }
}
