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
    #[serde(default)]
    parking: bool,
    #[serde(default)]
    receiving: bool,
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
    cart: Option<String>,
    taken: u8,
}
#[derive(serde::Deserialize)]
struct Line {
    product_id: String,
    quantity_milli: i64,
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
        let action = command
            .as_ref()
            .and_then(|v| v["action"].as_str())
            .unwrap_or("")
            .to_owned();
        let target = command
            .as_ref()
            .and_then(|v| v["id"].as_str())
            .unwrap_or("")
            .to_owned();
        if action == "park"
            && (!browser_is_online()
                || command.as_ref().is_some_and(|v| {
                    v["items"].as_str().is_some_and(|s| s.len() > 4096)
                        || v["cart"].as_array().is_some_and(|a| a.len() > 100)
                }))
        {
            status.set("Titipan perlu koneksi. Maksimal 100 item dan 4 KB rincian.".into());
            return;
        }
        if action == "park"
            && !update(&|rows| {
                if let Some(t) = rows.iter_mut().find(|t| t.id == target) {
                    t.parking = true;
                }
            })
        {
            return;
        }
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
                    if action == "park" {
                        update(&|tickets| tickets.retain(|t| t.id != target));
                    }
                    if action == "received" {
                        update(&|tickets| {
                            if let Some(t) = tickets.iter_mut().find(|t| t.id == target) {
                                t.receiving = false;
                                t.id = new_uuid_v7();
                            }
                        });
                    }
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
                Err(error) => {
                    if action == "park"
                        && matches!(error, api::ApiError::Server { status: 400, .. })
                    {
                        update(&|rows| {
                            if let Some(t) = rows.iter_mut().find(|t| t.id == target) {
                                t.parking = false;
                            }
                        });
                    }
                    status.set(format!(
                        "{} Muat ulang untuk memastikan status.",
                        error.display_message()
                    ))
                }
            }
        });
    };
    let receive = move |row: &Task| {
        let Some(cart) = row
            .cart
            .as_ref()
            .and_then(|c| serde_json::from_str::<Vec<Line>>(c).ok())
        else {
            return;
        };
        let products = app.products.get_untracked();
        let mut lines = vec![];
        for l in cart {
            let Some(p) = products.iter().find(|p| p.id == l.product_id && p.active) else {
                app.notify("Sinkronkan katalog di HP ini dulu", true);
                return;
            };
            lines.push(CartItem {
                product_id: p.id.clone(),
                sku: p.sku.clone(),
                unit: p.unit.clone(),
                name: p.name.clone(),
                unit_price_idr: p.price_idr,
                unit_cost_idr: p.cost_idr,
                quantity_milli: l.quantity_milli,
            });
        }
        if update(&|tickets| {
            tickets.retain(|t| t.id != row.id);
            tickets.push(Ticket {
                id: row.id.clone(),
                note: row.note.clone(),
                lines: lines.clone(),
                step: row.step,
                created: row.created.clone(),
                shared: false,
                parking: false,
                receiving: true,
            });
        }) {
            board(Some(
                serde_json::json!({"action":"received","step":row.step,"id":row.id}),
            ));
        }
    };
    let opened = RwSignal::new(false);
    wasm_bindgen_futures::spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(15000).await;
            if opened.try_get_untracked().is_none() {
                break;
            }
            if opened.get_untracked()
                && browser_is_online()
                && web_sys::window()
                    .and_then(|w| w.document())
                    .is_some_and(|d| !d.hidden())
            {
                board(None);
            }
        }
    });
    view! {
        <details class="orders" on:toggle=move |e|{let open=event_target::<web_sys::Element>(&e).has_attribute("open");opened.set(open);if open && browser_is_online(){board(None);}}>
            <summary>{title}{move || format!(" ({})", list.with(|v|v.len()))}</summary>
            <p>"Bagikan ke tim untuk pengerjaan saja. Pilih Titip lintas HP untuk memindahkan keranjang ke satu kasir lain. Hindari data pribadi. Stok berkurang saat bayar."</p>
            <input class="border rounded-lg w-full p-2" aria-label=hint placeholder=hint maxlength="120" prop:value=move ||note.get() on:input=move |e|note.set(event_target_value(&e)) />
            <button disabled=move ||busy.get() || app.cart.with(|v|v.is_empty()) || note.with(|n|n.trim().is_empty()) on:click=move |_|{
                if discount.get_untracked()!=0 || taxed.get_untracked() || member.get_untracked().is_some() || !cash.get_untracked().is_empty(){
                    app.notify("Simpan sebelum mengisi diskon, pajak, anggota atau pembayaran.",true);return;
                }
                let ticket=Ticket{shared:false,parking:false,receiving:false,id:new_uuid_v7(),note:note.get_untracked(),lines:app.cart.get_untracked(),step:0,created:now_utc_rfc3339()};
                if update(&|rows|rows.push(ticket.clone())){app.cart.set(vec![]);note.set(String::new());}
            }>"Simpan keranjang"</button>
            {move ||list.get().into_iter().map(|t|{
                let step=t.step.min(steps.len()-1);
                let next_id=t.id.clone();
                let shared=t.shared;
                let locked=t.parking||t.receiving;
                let receipt=serde_json::json!({"action":"received","id":t.id,"step":step});
                let park=serde_json::json!({"action":"park","id":t.id,"note":t.note,"step":step,"last_step":steps.len()-1,"cart":t.lines.iter().map(|l|serde_json::json!({"product_id":l.product_id,"quantity_milli":l.quantity_milli})).collect::<Vec<_>>()});
                let id=t.id.clone();
                let text=t.lines.iter().map(|l|format!("{} {} {}",QuantityMilli(l.quantity_milli).format_display(),l.unit,l.name)).collect::<Vec<_>>().join(" · ");
                let payload=serde_json::json!({"action":"share","id":t.id,"note":t.note,"items":text,"step":step,"last_step":steps.len()-1});
                let mut park=park;park["items"]=serde_json::json!(text);
                view!{
                    <div class="ticket">
                        <b>{t.note.clone()}" · "{if shared {"Dibagikan ke tim"}else{steps[step]}}</b>
                        <p>{format_wib_timestamp(&t.created)}</p><p>{text}</p>
                        {steps.get(step+1).filter(|_|!shared&&!locked).map(|name|view!{
                            <button disabled=move ||loading.get() on:click=move |_|{update(&|v|if let Some(r)=v.iter_mut().find(|r|r.id==next_id){r.step=step+1;});}>{format!("→ {name}")}</button>
                        })}
                        {(!shared&&!locked).then(||view!{<button disabled=move ||loading.get() on:click=move |_|board(Some(payload.clone()))>"Bagikan ke tim"</button>})}
                        {(!shared&&!t.receiving).then(||view!{<button disabled=move ||loading.get() on:click=move |_|board(Some(park.clone()))>{if t.parking{"Ulangi kirim ke outlet"}else{"Titip lintas HP"}}</button>})}
                        {t.receiving.then(||view!{<button disabled=move ||loading.get() on:click=move |_|board(Some(receipt.clone()))>"Selesaikan penerimaan"</button>})}
                        <button disabled=move ||locked||busy.get()||loading.get() on:click=move |_|{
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
                <p>"Diperbarui setiap 15 detik saat terbuka. Ambil titipan, lalu simpan di HP ini sebelum membuka kasir."</p>
                {move ||tasks.get().into_iter().map(|row|{
                    let advance=serde_json::json!({"action":"advance","id":row.id,"step":row.step});
                    let archive=serde_json::json!({"action":"archive","id":row.id,"step":row.step});
                    let parked=row.cart.is_some();
                    let claimed=row.taken==1;
                    let take=serde_json::json!({"action":"take","id":row.id,"step":row.step});
                    let copy=row.clone();
                    let current=steps.get(row.step).copied().unwrap_or("Periksa tahap");
                    view!{
                        <article>
                            <b>{row.note}</b><p>{format_wib_timestamp(&row.created)}</p>
                            <p>{row.items}</p>
                            <strong>{current}</strong>
                            {parked.then(||view!{<button disabled=move ||loading.get() on:click=move |_|if claimed{receive(&copy)}else{board(Some(take.clone()))}>{if claimed{"Simpan di HP ini"}else{"Ambil titipan"}}</button>})}
                            {steps.get(row.step+1).filter(|_|!parked&&row.step<row.last_step).map(|next| view!{
                                <button disabled=move ||loading.get() on:click=move |_|board(Some(advance.clone()))>{format!("→ {next}")}</button>
                            })}
                            {(!parked&&(row.step==row.last_step || row.mine==1)).then(||view!{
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
