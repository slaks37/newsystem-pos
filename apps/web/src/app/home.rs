use super::*;
use newsystem_pos_shared_types::{GrowthProgression, PartnershipWorkspace, TrainingLesson};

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
    let token = auth.token.clone();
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
            if let Ok(mut v) = api::send_json::<(), Vec<TrainingLesson>>(
                "GET",
                "/api/v1/team-training/lessons",
                Some(&t),
                None,
            )
            .await
            {
                training::prioritize(&mut v, auth.sector);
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
                    format!(
                        "{} · {}",
                        v.applications[0].status.label(),
                        v.applications[0].title
                    )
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
            <button class="sell-tile" on:click=move |_|go(ActiveTab::Sell)>"Buka kasir →"</button>
            <button on:click=move |_|go(ActiveTab::Catalog)><strong>"Produk & Stok"</strong>{move ||s.products.with(|ps|format!("{} produk menipis",ps.iter().filter(|p|p.active&&!p.is_service&&p.stock_milli<=p.min_stock_milli).count()))}</button>
            <button on:click=move |_|go(ActiveTab::Purchases)><strong>"Barang masuk"</strong>"Foto nota atau buat pesanan"</button>
            <button class="report-tile" on:click=move |_|go(ActiveTab::Reports)>
                <b>"Laporan outlet · seluruh periode →"</b><span data-summary="true">{snapshot}</span>
            </button>
            <details class="col-span-full"><summary class="font-semibold cursor-pointer">"Level Up, pelatihan & kemitraan"</summary>
            <div class="owners mt-3">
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
            <button class="learn-tile" on:click=move |_|go(ActiveTab::Training)><strong>"Belajar UMKM →"</strong><span>{move ||lessons.get()}</span></button>
            <button class="partner-tile" on:click=move |_|go(ActiveTab::Partnership)><strong>"Kemitraan →"</strong><span>{move ||partner.get()}</span></button>
            </div></details>
            <div class="coach-tile">
                <div class="flex items-center justify-between"><strong>"AI Coach"</strong><button on:click=move |_|go(ActiveTab::ConnectAi)>"Hubungkan AI →"</button></div>
                <p>"Latihan hari ini · "{tip}</p>
                <button class="coach-alert" on:click=move |_|go(ActiveTab::Catalog)>
                    {move ||s.products.with(|products|{
                        if products.is_empty(){return "Siapkan katalog pertama →".to_owned();}
                        if let Some(p)=products.iter().find(|p|p.active && p.price_idr<=p.cost_idr){
                            return format!("Cek harga {} · harga jual tidak melebihi modal →",p.name);
                        }
                        let low=products.iter().filter(|p|!p.is_service && p.active && p.stock_milli<=p.min_stock_milli).count();
                        format!("{low} produk di batas stok atau kurang · Periksa →")
                    })}
                </button>
                <Practice sector=auth.sector />
                <details><summary>"Tanya AI Coach"</summary>
                    <textarea class="w-full border rounded-xl p-2" aria-label="Pertanyaan untuk AI" maxlength="600" prop:value=question></textarea>
                    <label><input type="checkbox"/>" Sertakan ringkasan laporan di bawah"</label>
                    <button type="button" data-coach="local">"Minta saran"</button>
                    <button type="button" data-cloud="true">"Tanya AI online"</button>
                    <p>"Mode online mengirim pertanyaan dan ringkasan yang dipilih ke Cloudflare. Hindari data pribadi."</p>
                    <button data-copy="prompt">"Salin pertanyaan"</button>
                    <output aria-live="polite">"Minta saran memakai model lokal. Gunakan AI online jika HP belum mendukung."</output>
                </details>
            </div>
            <ns-tools prop:session=auth.token data-outlet=auth.outlet_id data-salon=(auth.sector==SectorCode::Salon).to_string()></ns-tools>
        </section>
    }
}

#[component]
fn Practice(sector: SectorCode) -> impl IntoView {
    use SectorCode::*;
    let (title, labels) = match sector {
        FoodBeverage => (
            "Hitung HPP menu",
            [
                "Bahan satu batch (Rp)",
                "Biaya lain per batch (Rp)",
                "Porsi per batch",
                "Harga per porsi (Rp)",
            ],
        ),
        Retail => (
            "Konversi dus ke satuan",
            [
                "Isi per dus",
                "Jumlah dus",
                "Tambahan satuan",
                "Harga per satuan (Rp)",
            ],
        ),
        Minimarket => (
            "Kapan harus kulakan?",
            [
                "Penjualan per hari",
                "Waktu kirim (hari)",
                "Stok cadangan",
                "Stok tersedia",
            ],
        ),
        Laundry => (
            "Hitung tagihan laundry",
            [
                "Berat (kg)",
                "Minimum (kg)",
                "Tarif per kg (Rp)",
                "DP yang diterima (Rp)",
            ],
        ),
        Carwash => (
            "Bagi komisi tim cuci",
            [
                "Nilai layanan (Rp)",
                "Komisi tim (%)",
                "Jumlah petugas",
                "Bonus tim (Rp)",
            ],
        ),
        Salon => (
            "Hitung komisi stylist",
            [
                "Nilai layanan (Rp)",
                "Komisi layanan (%)",
                "Penjualan produk (Rp)",
                "Komisi produk (%)",
            ],
        ),
    };
    let values = [(); 4].map(|_| RwSignal::new(String::new()));
    let result = move || {
        let mut numbers = [0i128; 4];
        for (i, field) in values.iter().enumerate() {
            let raw = field.get().replace(',', ".");
            let decimal = matches!(
                (sector, i),
                (Laundry, 0 | 1) | (Carwash | Salon, 1) | (Salon, 3)
            );
            if raw.is_empty() {
                return "Lengkapi empat angka. Isi 0 jika tidak ada.".to_string();
            }
            let (whole, part) = raw.split_once('.').unwrap_or((&raw, ""));
            if whole.is_empty()
                || whole.len() > 12
                || !whole
                    .bytes()
                    .chain(part.bytes())
                    .all(|c| c.is_ascii_digit())
                || part.len() > if decimal { 3 } else { 0 }
            {
                return format!("Periksa {}", labels[i]);
            }
            let digits = if decimal {
                format!("{whole}{part:0<3}")
            } else {
                whole.to_string()
            };
            let Ok(n) = digits.parse::<i128>() else {
                return format!("Periksa {}", labels[i]);
            };
            numbers[i] = n;
        }
        let [a, b, c, d] = numbers;
        let idr = |n: i128| {
            i64::try_from(n)
                .map(|n| MoneyIdr(n).format_idr())
                .unwrap_or_else(|_| "di luar batas".into())
        };
        let pct = |amount: i128, rate: i128| (amount * rate + 50000) / 100000;
        match sector {
            FoodBeverage if c > 0 => format!(
                "HPP per porsi ≈ {} · Selisih satu batch {}",
                idr((a + b + c / 2) / c),
                idr(d * c - a - b)
            ),
            Retail if a > 0 => format!("{} satuan · Total {}", a * b + c, idr((a * b + c) * d)),
            Minimarket if a > 0 => format!(
                "Stok cukup {} hari penuh · Ambang {} unit · {}",
                d / a,
                a * b + c,
                if d <= a * b + c {
                    "Pesan ulang sekarang"
                } else {
                    "Masih di atas ambang"
                }
            ),
            Laundry if a > 0 && c > 0 => {
                let bill = (a.max(b) * c + 500) / 1000;
                format!(
                    "Tagihan {} · {} {}",
                    idr(bill),
                    if bill >= d { "Sisa" } else { "Lebih bayar" },
                    idr((bill - d).abs())
                )
            }
            Carwash if b <= 100000 && c > 0 => {
                let team = pct(a, b) + d;
                format!(
                    "Tim {} · Per orang {} · Sisa pembagian {}",
                    idr(team),
                    idr(team / c),
                    idr(team % c)
                )
            }
            Salon if b <= 100000 && d <= 100000 => format!(
                "Komisi jasa {} · Produk {} · Total {}",
                idr(pct(a, b)),
                idr(pct(c, d)),
                idr(pct(a, b) + pct(c, d))
            ),
            _ => "Cek pembagi, tarif, berat, dan persentase (0–100%).".into(),
        }
    };
    view! {
        <details class="practice">
            <summary>{title}</summary>
            <p class="text-xs">"Simulasi di HP. Hasil tidak mengubah transaksi atau laporan."</p>
            <div class="grid grid-cols-2 gap-3 mt-3">
                {labels.into_iter().enumerate().map(|(i,label)|view!{
                    <label class="text-xs grid gap-1">{label}
                        <input inputmode="decimal" class="border w-full rounded-lg p-2" maxlength="16" on:input=move |ev|values[i].set(event_target_value(&ev))/>
                    </label>
                }).collect_view()}
            </div>
            <output aria-live="polite" class="font-bold">{result}</output>
        </details>
    }
}
