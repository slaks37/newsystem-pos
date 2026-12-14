use super::*;
use karsa_shared_types::{GrowthProgression, PartnershipWorkspace, TrainingLesson};

fn focus(sector: SectorCode) -> (&'static str, &'static str, &'static str) {
    match sector {
        SectorCode::FoodBeverage=>("Kuliner","Hitung biaya satu porsi lengkap dengan kemasan. Bandingkan dengan harga menu terlaris.","Bagaimana mengurangi bahan terbuang tanpa menurunkan kualitas menu?"),
        SectorCode::Retail=>("Retail","Cocokkan nota tempo dengan saldo pelanggan sebelum mengirim barang berikutnya.","Bagaimana menjaga margin saat harga pemasok naik?"),
        SectorCode::Minimarket=>("Minimarket","Cek tanggal kedaluwarsa dan hitung ulang barang dengan selisih stok terbesar.","Bagaimana menyusun prioritas pembelian ulang dengan modal terbatas?"),
        SectorCode::Laundry=>("Laundry","Cek nota yang harus siap hari ini. Konfirmasi jumlah potong sebelum serah terima.","Bagaimana mempercepat penyelesaian cucian tanpa menambah mesin?"),
        SectorCode::Carwash=>("Carwash","Catat waktu tiap kendaraan masuk dan keluar untuk menemukan jam antrean terpanjang.","Bagaimana membagi pekerjaan agar jalur cuci tidak menganggur?"),
        SectorCode::Salon=>("Salon","Cek jadwal setiap stylist dan tawarkan kunjungan berikutnya saat pelanggan membayar.","Bagaimana meningkatkan kunjungan ulang tanpa diskon besar?"),
    }
}
#[component]
pub(super) fn OwnerHome() -> impl IntoView {
    let s = expect_context::<AppState>();
    let auth = s.auth.get_untracked().unwrap();
    let (sector, tip, question) = focus(auth.sector);
    let level = RwSignal::new(None::<GrowthProgression>);
    let lessons = RwSignal::new("Buka kelas dan kuis".to_string());
    let partner = RwSignal::new("Lihat pengajuan".to_string());
    let status = RwSignal::new("Progres perlu koneksi internet");
    let token = auth.token;
    if browser_is_online() {
        status.set("Memeriksa progres…");
        let t = token.clone();
        spawn_local(async move {
            match api::send_json::<(), GrowthProgression>(
                "POST",
                "/api/v1/growth/progression/refresh",
                Some(&t),
                None,
            )
            .await
            {
                Ok(data) => {
                    let _ = level.try_set(Some(data));
                }
                Err(_) => {
                    let _ = status.try_set("Buka Level Up untuk verifikasi ulang");
                }
            }
        });
        let t = token.clone();
        spawn_local(async move {
            if let Ok(v) = api::send_json::<(), Vec<TrainingLesson>>(
                "GET",
                "/api/v1/team-training/lessons",
                Some(&t),
                None,
            )
            .await
            {
                if !v.is_empty() {
                    let done = v.iter().filter(|l| l.first_passed_at.is_some()).count();
                    let _ = lessons.try_set(format!(
                        "{done}/{} lulus · {}",
                        v.len(),
                        v.iter()
                            .find(|l| l.first_passed_at.is_none())
                            .map(|l| l.title.as_str())
                            .unwrap_or("Ulangi materi")
                    ));
                }
            }
        });
        spawn_local(async move {
            if let Ok(v) = api::send_json::<(), PartnershipWorkspace>(
                "GET",
                "/api/v1/partnership/applications",
                Some(&token),
                None,
            )
            .await
            {
                let _ = partner.try_set(if !v.applications.is_empty() {
                    format!("Pantau · {}", v.applications[0].title)
                } else if v.intake_enabled {
                    "Mulai pengajuan".into()
                } else {
                    "Pendaftaran ditutup".into()
                });
            }
        });
    }
    let go = move |tab| {
        s.home.set(false);
        s.active_tab.set(tab);
        if let Some(w) = web_sys::window() {
            w.scroll_to_with_x_and_y(0., 0.);
        }
    };
    let snapshot = move || {
        s.report.with(|r| {
            r.as_ref()
                .map(|r| {
                    format!(
                        "Penjualan bersih {} · Laba kotor {} · {} transaksi",
                        MoneyIdr(r.net_revenue_idr).format_idr(),
                        MoneyIdr(r.gross_profit_idr).format_idr(),
                        r.sales_count
                    )
                })
                .unwrap_or_else(|| "Ringkasan belum tersedia".into())
        })
    };
    view! {
        <section class="owners" data-testid="owner-home">
            <button class="level-tile" on:click=move |_|go(ActiveTab::Growth)>
                <small>{sector}"  /  LEVEL UP →"</small>
                {move || level.with(|data| match data {
                    Some(d)=>{
                        let mission=d.missions.iter().filter(|m|m.award.is_none()).max_by_key(|m|m.recommended);
                        view!{
                            <strong>{d.current_level.map(|l|l.name()).unwrap_or("Mulai usaha")}" · "{d.total_xp}" XP"</strong>
                            {mission.map(|m|view!{
                                <span>{format!("{} · +{} XP",m.title,m.xp)}</span>
                                <progress max=m.required.max(1).to_string() value=m.actual.to_string() aria-label="Progres misi"></progress>
                                <span>{m.requirement.clone()}</span>
                            })}
                            <span>{format!("{} misi tercapai · Lihat semua",d.missions.iter().filter(|m|m.award.is_some()).count())}</span>
                        }.into_any()
                    },
                    None=>view!{<strong>"Level Up"</strong><span>{move ||status.get()}</span>}.into_any()
                })}
            </button>
            <button class="learn-tile" on:click=move |_|go(ActiveTab::Training)><strong>"Pelatihan →"</strong><span>{move ||lessons.get()}</span></button>
            <button class="partner-tile" on:click=move |_|go(ActiveTab::Partnership)><strong>"Kemitraan →"</strong><span>{move ||partner.get()}</span></button>
            <div class="coach-tile">
                <div class="flex items-center justify-between"><strong>"AI Coach"</strong><button on:click=move |_|go(ActiveTab::ConnectAi)>"Hubungkan AI →"</button></div>
                <p>"Latihan hari ini · "{tip}</p>
                <button class="coach-alert" on:click=move |_|go(ActiveTab::Catalog)>
                    {move ||s.products.with(|products|{
                        if products.is_empty(){return "Siapkan katalog pertama →".to_owned();}
                        if let Some(p)=products.iter().find(|p|p.active && p.price_idr<=p.cost_idr){
                            return format!("Cek harga {} · harga jual tidak melebihi modal →",p.name);
                        }
                        let low=products.iter().filter(|p|p.active && p.stock_milli<=p.min_stock_milli).count();
                        format!("{low} produk di batas stok atau kurang · Periksa →")
                    })}
                </button>
                <details><summary>"Tanya AI di perangkat"</summary>
                    <textarea class="w-full border rounded-xl p-2" aria-label="Pertanyaan untuk AI" maxlength="600" prop:value=question></textarea>
                    <label><input type="checkbox"/>" Sertakan ringkasan laporan di bawah"</label>
                    <button type="button" data-coach="local">"Minta saran"</button>
                    <button data-copy="prompt">"Salin pertanyaan"</button>
                    <output aria-live="polite">"Memerlukan model AI yang sudah tersedia di browser."</output>
                </details>
            </div>
            <button class="report-tile" on:click=move |_|go(ActiveTab::Reports)>
                <b>"Laporan outlet · seluruh periode →"</b><span data-summary="true">{snapshot}</span>
            </button>
            <button class="sell-tile" on:click=move |_|go(ActiveTab::Sell)>"Buka kasir →"</button>
        </section>
    }
}
