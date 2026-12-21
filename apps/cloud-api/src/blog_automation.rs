use crate::{
    db::{d1_i64, d1_str, ApiFailure},
    json_response,
};
use chrono::{Datelike, Duration, Timelike, Utc};
use newsystem_pos_mcp_tools::hash_mcp_token;
use newsystem_pos_platform_intelligence::{PlatformRole, PlatformSessionClaims};
use newsystem_pos_shared_types::{new_uuid_v7, now_utc_rfc3339};
use serde_json::{json, Value};
use worker::{D1Database, Env, Method, Request, Response};

pub async fn settings(
    req: &mut Request,
    db: &D1Database,
    actor: &PlatformSessionClaims,
    method: &Method,
) -> Result<Response, ApiFailure> {
    if !matches!(
        actor.role,
        PlatformRole::PlatformOwner | PlatformRole::MarketingAdmin
    ) {
        return Err(ApiFailure::forbidden("Khusus pemilik dan admin pemasaran"));
    }
    if method == &Method::Post {
        let body = req
            .json::<Value>()
            .await
            .map_err(|_| ApiFailure::bad_request("Periksa tindakan"))?;
        match body["action"].as_str() {
            Some("pair") => {
                let code = crate::blog_mcp::random_token()?;
                db.prepare(
                    "UPDATE blog_automation SET pair_hash=?1,pair_until=unixepoch()+600 WHERE id=1",
                )
                .bind(&[d1_str(&hash_mcp_token(&code))])?
                .run()
                .await?;
                return Ok(json_response(200, &json!({"code":code}))?);
            }
            Some("revoke") => {
                db.batch(vec![
                    db.prepare(
                        "UPDATE blog_automation SET pair_hash=NULL,pair_until=NULL WHERE id=1",
                    ),
                    db.prepare(
                        "DELETE FROM blog_mcp_grants WHERE client_id='new-system-blog-chatgpt'",
                    ),
                ])
                .await?;
            }
            Some("enable") => {
                db.prepare("UPDATE blog_automation SET enabled=1,enabled_since=unixepoch() WHERE id=1 AND enabled=0").run().await?;
            }
            Some("pause") => {
                db.prepare("UPDATE blog_automation SET enabled=0 WHERE id=1")
                    .run()
                    .await?;
            }
            _ => return Err(ApiFailure::bad_request("Tindakan tidak tersedia")),
        }
    }
    let status=db.prepare("SELECT enabled,last_check,last_error,
 (SELECT title FROM content_items WHERE author_user_id='blog-daily' AND status='SCHEDULED' AND unixepoch(scheduled_at)>=enabled_since ORDER BY scheduled_at LIMIT 1) AS next_title,
 (SELECT MAX(grant_expires) FROM blog_mcp_grants WHERE client_id='new-system-blog-chatgpt' AND grant_expires>unixepoch() AND refresh_hash IS NOT NULL) AS connected_until,
 (SELECT title FROM content_items WHERE author_user_id='blog-daily' AND status='PUBLISHED' ORDER BY published_at DESC LIMIT 1) AS last_title
 FROM blog_automation WHERE id=1").first::<Value>(None).await?;
    Ok(json_response(200, &status)?)
}

const SECTORS: [&str; 10] = [
    "kedai kopi",
    "toko sembako",
    "laundry kiloan",
    "salon",
    "warung makan",
    "toko pakaian",
    "bengkel sepeda",
    "toko roti",
    "usaha cuci mobil",
    "toko alat tulis",
];
const TOPICS: [(&str, &str); 12] = [
    (
        "Menentukan batas pesanan saat jam ramai",
        "/tools/kalkulator-target-harian",
    ),
    (
        "Mencegah belanja stok berlebihan",
        "/tools/kalkulator-restock",
    ),
    (
        "Mencatat biaya yang sering terlewat",
        "/tools/kalkulator-hpp",
    ),
    (
        "Menguji harga sebelum mengubah daftar harga",
        "/tools/kalkulator-margin",
    ),
    (
        "Menyiapkan serah terima shift",
        "/learn/operasional-pos-dasar/shift-kasir",
    ),
    (
        "Menyusun anggaran belanja mingguan",
        "/tools/kalkulator-arus-kas",
    ),
    (
        "Mengukur dampak promo terhadap hasil usaha",
        "/learn/operasional-pos-dasar/umkm-promo",
    ),
    (
        "Menangani keluhan sampai tuntas",
        "/learn/operasional-pos-dasar/umkm-layanan",
    ),
    (
        "Menetapkan target untuk menutup biaya tetap",
        "/tools/kalkulator-bep",
    ),
    (
        "Membandingkan dua pemasok",
        "/learn/operasional-pos-dasar/umkm-pemasok",
    ),
    (
        "Mengajak pelanggan kembali tanpa mengganggu",
        "/learn/operasional-pos-dasar/umkm-pelanggan",
    ),
    (
        "Memeriksa kesiapan membuka cabang",
        "/tools/kalkulator-ekspansi",
    ),
];

pub async fn tick(db: &D1Database, env: &Env) -> Result<(), ApiFailure> {
    let now = Utc::now();
    let Some(since) = db
        .prepare("SELECT enabled_since FROM blog_automation WHERE id=1 AND enabled=1")
        .first::<i64>(Some("enabled_since"))
        .await?
    else {
        return Ok(());
    };
    let mut local = now + Duration::hours(7);
    let mut start = now.timestamp() - i64::from(local.num_seconds_from_midnight()) + 8 * 3600;
    let mut key = format!("praktik-{}", local.format("%Y-%m-%d"));
    if since > start
        || (now.timestamp() > start
            && db
                .prepare("SELECT 1 AS found FROM content_items WHERE slug=?1")
                .bind(&[d1_str(&key)])?
                .first::<i32>(Some("found"))
                .await?
                .is_some())
    {
        start += 86400;
        local += Duration::days(1);
        key = format!("praktik-{}", local.format("%Y-%m-%d"));
    }
    if db
        .prepare("SELECT 1 AS found FROM content_items WHERE slug=?1")
        .bind(&[d1_str(&key)])?
        .first::<i32>(Some("found"))
        .await?
        .is_some()
    {
        return Ok(());
    }
    let scheduled = chrono::DateTime::from_timestamp(start, 0)
        .ok_or_else(|| ApiFailure::internal("Tanggal tidak valid"))?
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let day = local.num_days_from_ce() as usize;
    let (topic, link) = TOPICS[day % TOPICS.len()];
    let sector = SECTORS[(day / TOPICS.len() + day) % SECTORS.len()];
    let focus = [
        "saat akhir pekan",
        "ketika tim berganti",
        "menjelang musim ramai",
        "pada hari sepi",
        "saat membuka cabang",
        "dengan tim kecil",
        "setelah libur panjang",
        "menjelang tutup bulan",
        "saat biaya naik",
        "pada awal usaha",
    ][(day / 120) % 10];
    let title = format!("{topic} di {sector} {focus}");
    let stamp = now_utc_rfc3339();
    let generated = generate(env, &title).await;
    let (text,note)=match generated {
        Some(text)=>(text,"Artikel ini disusun otomatis dengan bantuan AI. Contoh yang digunakan bersifat ilustratif."),
        None=>(practice(day,sector,focus),"Latihan editorial New System POS. Contoh ini menggunakan simulasi.")
    };
    let excerpt=format!("Panduan untuk pemilik {sector} yang ingin {}. Pelajari contoh situasi, langkah praktis, dan cara mengecek hasilnya.",topic.to_lowercase());
    let body=format!("{text}\n\n## Coba di usaha Anda\n[Gunakan panduan atau alat latihan terkait]({link}) untuk menilai kondisi usaha Anda.\n\n{note}");
    let id = new_uuid_v7();
    db.batch(vec![
 db.prepare("INSERT INTO content_items(id,slug,title,excerpt,body_markdown,category,content_type,author_user_id,author_name,status,scheduled_at,created_at,updated_at,seo_title,seo_description)
 SELECT ?1,?2,?3,?4,?5,'Praktik UMKM','BLOG_ARTICLE','blog-daily','Editorial New System POS','SCHEDULED',?8,?6,?6,?3,?4 FROM blog_automation
 WHERE id=1 AND enabled=1 AND enabled_since<=?7 ON CONFLICT(slug) DO NOTHING")
 .bind(&[d1_str(&id),d1_str(&key),d1_str(&title),d1_str(&excerpt),d1_str(&body),d1_str(&stamp),d1_i64(start)?,d1_str(&scheduled)])?,
 db.prepare("INSERT INTO content_revisions(id,content_id,version,title,body_markdown,edited_by,created_at) SELECT ?1,id,1,title,body_markdown,author_name,created_at FROM content_items WHERE id=?2").bind(&[d1_str(&new_uuid_v7()),d1_str(&id)])?,
 db.prepare("UPDATE blog_automation SET last_check=?1,last_error=NULL WHERE id=1").bind(&[d1_str(&stamp)])?
 ]).await?;
    Ok(())
}

// Only public editorial scenarios go to Workers AI, never customer records.
async fn generate(env: &Env, title: &str) -> Option<String> {
    let ai = env.ai("AI").ok()?;
    let data:Value=ai.run("@cf/meta/llama-3.2-3b-instruct",json!({
 "max_tokens":1500,
 "messages":[{"role":"system","content":"Tulis artikel praktis berbahasa Indonesia untuk pemilik UMKM sepanjang 280 hingga 400 kata. Langsung jawab masalahnya tanpa mengulang judul. Sertakan contoh situasi fiktif spesifik, langkah kerja dan cara mengevaluasi hasil setiap minggu. Pisahkan bagian dengan subjudul Markdown ## dan paragraf pendek. Akhiri dengan kalimat lengkap. Tanpa sapaan, komentar penulis, klaim produk, statistik, angka perhitungan, tautan, merek, kutipan, testimoni atau saran investasi, hukum dan medis."},{"role":"user","content":title}]
 })).await.ok()?;
    let text = data["choices"][0]["message"]["content"]
        .as_str()
        .or_else(|| data["response"].as_str())?
        .trim();
    let lower = text.to_lowercase();
    if !(900..=8000).contains(&text.len())
        || !text.ends_with(['.', '!', '?'])
        || !text.contains("## ")
        || [
            "http",
            "www.",
            "<",
            ">",
            "](",
            "@",
            "sebagai ai",
            "maaf,",
            "lorem ipsum",
        ]
        .iter()
        .any(|v| lower.contains(v))
    {
        return None;
    }
    Some(text.to_string())
}

// Editorial exercises keep publication independent of the inference service.
fn practice(day: usize, sector: &str, focus: &str) -> String {
    let (item, unit) = [
        ("kopi susu", "gelas"),
        ("beras", "kilogram"),
        ("cuci dan setrika", "kilogram"),
        ("potong rambut", "sesi"),
        ("nasi lauk", "porsi"),
        ("kaus polos", "potong"),
        ("servis rem", "pekerjaan"),
        ("roti isi", "buah"),
        ("cuci bagian luar", "kendaraan"),
        ("buku tulis", "buah"),
    ][(day / TOPICS.len() + day) % SECTORS.len()];
    let (first,example,check)=[
 ("Cari tahap yang paling sering membuat pembeli menunggu. Ukur berapa pesanan yang benar-benar selesai, termasuk waktu merapikan dan menyerahkan pesanan.","Jika tim menyelesaikan 12 pesanan dalam satu jam dan empat pesanan sebelumnya masih menunggu, ruang untuk pesanan baru tinggal delapan pada jam tersebut. Sisakan waktu cadangan untuk mengatasi kendala.","Bandingkan waktu selesai yang dijanjikan dengan waktu serah terima. Kurangi kuota pada jam yang paling sering terlambat."),
 ("Pisahkan bahan atau barang yang siap digunakan dari persediaan rusak dan barang yang sudah dipesan pelanggan.","Bila kebutuhan harian delapan unit dan pemasok memerlukan tiga hari, siapkan 24 unit untuk masa tunggu. Tambahkan cadangan enam unit. Pesan ulang saat tersisa 30 unit jika belum ada pengiriman berjalan.","Catat kapan barang datang dan berapa unit tersisa. Sesuaikan cadangan jika pemasok sering datang terlambat."),
 ("Telusuri satu pesanan dari awal hingga diserahkan. Tandai setiap bahan habis pakai, kemasan dan biaya langsung yang muncul di tiap tahap.","Jika ada Rp60.000 biaya pendukung yang belum tercatat untuk 30 pesanan sejenis, biaya per pesanan bertambah Rp2.000. Jangan masukkan pengeluaran yang sama ke dua kelompok biaya.","Cocokkan jumlah bahan terpakai dengan nota dan sisa persediaan. Selidiki perbedaan sebelum mengubah harga."),
 ("Tentukan dahulu berapa sisa penjualan yang perlu dipertahankan. Harga lebih tinggi masih bisa menghasilkan sisa lebih kecil jika jumlah pesanan turun terlalu jauh.","Misalkan harga awal Rp40.000 dan biaya langsung Rp25.000. Dua puluh penjualan menyisakan Rp300.000 sebelum biaya tetap. Harga baru Rp45.000 menyisakan Rp20.000 per penjualan. Anda memerlukan 15 penjualan untuk menyamai hasil awal. Jika hanya terjual 14, sisanya Rp280.000.","Bandingkan hari yang sama dalam dua minggu. Catat jumlah pembeli yang bertanya lalu batal, produk pengganti yang dipilih, serta nilai retur. Uji satu perubahan saja agar hasilnya bisa dibaca."),
 ("Tentukan jam batas pencatatan. Selesaikan pencatatan transaksi tertunda sebelum menyerahkan laci dan tanggung jawab pesanan.","Modal laci Rp200.000 ditambah penjualan tunai Rp650.000 dan dikurangi belanja tunai Rp80.000 menghasilkan saldo harapan Rp770.000. Pisahkan transaksi bank dari hitungan laci.","Minta petugas pengganti menghitung mandiri. Telusuri setiap selisih dengan struk dan bukti pengeluaran."),
 ("Urutkan pengeluaran menurut tanggal jatuh tempo. Sisihkan uang untuk kewajiban terdekat sebelum menambah belanja.","Jika saldo Rp900.000 dan tagihan besok Rp650.000, ruang belanja tinggal Rp250.000 sebelum menyisihkan cadangan. Pembayaran pelanggan yang belum masuk belum bisa dipakai.","Perbarui saldo setelah tutup toko. Tandai hari dengan saldo terendah sebelum menyetujui pembelian."),
 ("Ukur hasil promo dengan membandingkan sisa setelah biaya langsung pada dua periode yang setara.","Sepuluh transaksi biasa dengan sisa Rp12.000 menghasilkan Rp120.000. Jika promo menurunkan sisa menjadi Rp8.000, perlu 15 transaksi untuk hasil sama sebelum biaya iklan.","Hitung juga biaya tambahan untuk melayani lonjakan pesanan. Periksa apakah pembeli kembali setelah promo berakhir."),
 ("Dengarkan keluhan sampai selesai. Ulangi masalah dengan kalimat singkat dan pastikan pelanggan menyetujui ringkasannya.","Saat pesanan dinilai tidak sesuai, cocokkan permintaan awal dan hasil yang diterima. Sepakati pilihan penyelesaian yang tersedia serta waktu pemberian kabar berikutnya.","Periksa catatan yang belum ditutup setiap pergantian shift. Konfirmasikan penyelesaian kepada pembeli sebelum menandai selesai."),
 ("Bagi biaya tetap bulanan dengan sisa rata-rata per penjualan setelah biaya variabel. Gunakan rata-rata dari campuran penjualan yang benar-benar terjadi.","Biaya tetap Rp3.000.000 dan kontribusi Rp12.000 per pesanan memerlukan 250 pesanan per bulan. Untuk 25 hari buka, target rata-ratanya sepuluh pesanan per hari.","Perbarui target saat biaya langsung atau komposisi penjualan berubah. Catat hari sepi agar kekurangan bisa diantisipasi."),
 ("Minta dua penawaran untuk mutu dan jumlah yang sama. Sertakan ongkir serta jumlah yang layak pakai saat barang tiba.","Pemasok pertama meminta Rp480.000 ditambah ongkir Rp40.000 untuk 100 unit. Penawaran kedua Rp510.000 termasuk kirim. Dengan mutu sama, penawaran kedua lebih murah Rp100 per unit.","Simpan riwayat keterlambatan dan barang rusak. Tinjau lagi biaya per unit yang benar-benar dapat digunakan."),
 ("Minta izin sebelum mengirim pengingat. Tentukan manfaat pesan bagi pelanggan dan hormati permintaan untuk berhenti.","Ambil kelompok 30 pembeli baru bulan lalu. Jika enam orang kembali bulan ini, tingkat kembali kelompok itu 20 persen meski beberapa datang lebih dari sekali.","Bandingkan kelompok serupa setiap bulan. Periksa tanggapan pelanggan dan hentikan pesan yang tidak membantu."),
 ("Uji dahulu apakah toko lama tetap berjalan saat pemilik tidak berada di lokasi. Catat keputusan yang masih menunggu persetujuan pemilik.","Jika persiapan cabang memerlukan Rp24 juta dan simulasi sisa kas bulanan Rp2 juta, waktu pengembalian sederhana 12 bulan. Saat sisa kas turun separuh, waktunya menjadi 24 bulan.","Uji skenario sepi dan kebutuhan cadangan. Pisahkan biaya awal dari pengeluaran bulanan dan evaluasi kemampuan tim.")
 ][day%TOPICS.len()];
    format!("{first}\n\n## Mulai dari satu contoh di {sector}\nPilih {item} sebagai contoh {focus}. Catat jumlah dalam satuan {unit} agar perbandingan antarhari konsisten. Gunakan satu baris per hari dan tandai kejadian khusus seperti perubahan jam buka atau pesanan rombongan.\n\n## Simulasi keputusan\n{example}\n\n## Evaluasi setelah satu minggu\n{check}\n\nTuliskan satu keputusan yang akan diuji, nama penanggung jawab, dan tanggal pemeriksaan berikutnya. Gunakan catatan minggu pertama sebagai pembanding.")
}
