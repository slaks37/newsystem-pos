INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-paket',id,'umkm-paket','Tentukan harga paket yang tetap untung','Bandingkan harga normal, biaya langsung dan potongan.',
'Nasi Rp18.000 dan teh Rp6.000 biasanya terjual Rp24.000. Biaya langsung keduanya Rp15.000. Pada harga paket Rp21.000, pembeli hemat Rp3.000 dan tersisa Rp6.000 sebelum biaya tetap.

Latihan hari ini
Buka Paket & Bundling, pilih dua produk dan isi harga paket. Cek kembali sisa per paket setiap kali biaya atau harga berubah.',
'PUBLIC',10,1,'[{"id": "umkm-paket", "prompt": "Berapa yang tersisa dari paket setelah biaya langsung?", "options": ["Rp3.000", "Rp6.000", "Rp9.000"], "correct_index": 1}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-hpp',id,'umkm-hpp','Hitung biaya per unit layak jual','Masukkan kemasan dan produk rusak ke perhitungan.',
'Satu produksi menghabiskan Rp180.000 untuk bahan dan Rp20.000 untuk kemasan. Dari 50 unit, 10 rusak. Biaya Rp200.000 ditanggung oleh 40 unit yang dapat dijual.

Latihan hari ini
Catat hasil baik dan rusak selama tiga produksi. Bagi total biaya dengan jumlah unit baik dari ketiganya.',
'PUBLIC',11,1,'[{"id": "umkm-hpp", "prompt": "Berapa biaya per unit baik pada contoh ini?", "options": ["Rp4.000", "Rp4.500", "Rp5.000"], "correct_index": 2}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-margin',id,'umkm-margin','Bedakan margin dan markup','Pilih dasar hitung saat menentukan harga jual.',
'Barang bermodal Rp30.000 dijual Rp40.000. Selisih Rp10.000 dibagi harga jual menghasilkan margin 25%. Jika dibagi modal, markup sekitar 33%.

Latihan hari ini
Ambil tiga produk terlaris. Tulis harga jual dan biaya masing-masing, lalu hitung margin dengan pembagi yang sama.',
'PUBLIC',12,1,'[{"id": "umkm-margin", "prompt": "Berapa margin jika modal Rp15.000 dan harga Rp20.000?", "options": ["25%", "33%", "75%"], "correct_index": 0}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-impas',id,'umkm-impas','Berapa penjualan agar impas?','Ubah biaya tetap menjadi target harian.',
'Sewa dan gaji tetap Rp3 juta per bulan. Setelah biaya variabel, setiap pesanan menyumbang Rp10.000. Untuk menutup biaya tetap dibutuhkan 300 pesanan. Bila buka 25 hari, targetnya 12 pesanan per hari.

Latihan hari ini
Hitung dengan biaya tokomu. Bulatkan target ke atas dan bandingkan dengan rata-rata minggu lalu.',
'PUBLIC',13,1,'[{"id": "umkm-impas", "prompt": "Jika buka 20 hari untuk 300 pesanan, berapa target harian?", "options": ["12", "15", "20"], "correct_index": 1}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-kas',id,'umkm-kas','Pisahkan kas usaha dan uang pribadi','Cocokkan uang di laci dengan catatan harian.',
'Saldo awal Rp200.000 ditambah penjualan tunai Rp800.000 dan dikurangi belanja tunai Rp150.000 menghasilkan Rp850.000. Pembayaran digital tidak menambah isi laci.

Latihan hari ini
Hitung kas saat tutup shift. Catat penarikan pemilik terpisah dari belanja usaha dan telusuri selisih sebelum serah terima.',
'PUBLIC',14,1,'[{"id": "umkm-kas", "prompt": "Berapa kas setelah pemilik mengambil Rp50.000 dari Rp850.000?", "options": ["Rp900.000", "Rp850.000", "Rp800.000"], "correct_index": 2}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-arus',id,'umkm-arus','Susun arus kas tujuh hari','Antisipasi hari saat uang belanja tidak cukup.',
'Senin tersedia Rp500.000. Tagihan pemasok Selasa Rp650.000 dan pembayaran pelanggan baru masuk Rabu Rp400.000. Ada kekurangan Rp150.000 pada Selasa meski saldo akhir Rabu positif.

Latihan hari ini
Buat tujuh baris tanggal. Tambahkan penerimaan yang sudah pasti dan kurangi pembayaran jatuh tempo pada hari masing-masing. Bahas jadwal dengan pemasok sebelum saldo minus.',
'PUBLIC',15,1,'[{"id": "umkm-arus", "prompt": "Kapan terjadi kekurangan kas?", "options": ["Selasa", "Rabu", "Senin"], "correct_index": 0}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-stok',id,'umkm-stok','Tentukan waktu pesan ulang stok','Perhitungkan waktu kirim dan stok cadangan.',
'Produk terjual rata-rata 8 unit sehari. Pengiriman butuh 3 hari sehingga diperlukan 24 unit selama menunggu. Dengan cadangan 6 unit, mulai pesan saat stok mencapai 30 unit jika belum ada pesanan berjalan.

Latihan hari ini
Pilih lima produk cepat habis. Cek rata-rata penjualan dan catat keterlambatan pemasok untuk meninjau cadangan.',
'PUBLIC',16,1,'[{"id": "umkm-stok", "prompt": "Jika pengiriman menjadi 4 hari dan cadangan tetap 6, kapan pesan ulang?", "options": ["32 unit", "38 unit", "24 unit"], "correct_index": 1}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-opname',id,'umkm-opname','Telusuri selisih stok','Periksa satuan sebelum mengoreksi jumlah.',
'Sistem mencatat 36 botol. Rak berisi dua dus isi 12 dan sembilan botol lepas, total 33. Selisih tiga bisa berasal dari barang rusak, transaksi tertunda atau lokasi lain.

Latihan hari ini
Tentukan waktu hitung, cek gudang dan rak, lalu minta orang kedua menghitung ulang. Catat alasan sebelum menerapkan koreksi stok.',
'PUBLIC',17,1,'[{"id": "umkm-opname", "prompt": "Tindakan pertama saat jumlah berbeda?", "options": ["Hapus produk", "Ubah harga", "Hitung ulang dan cek catatan"], "correct_index": 2}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-pemasok',id,'umkm-pemasok','Bandingkan penawaran pemasok','Gunakan biaya sampai toko per unit.',
'Pemasok A menawarkan 100 unit seharga Rp450.000 dengan ongkir Rp60.000. Pemasok B menawarkan 100 unit Rp490.000 termasuk ongkir. Dengan mutu setara, B lebih murah Rp200 per unit.

Latihan hari ini
Buat tabel harga, ongkir, jumlah layak jual dan lama pengiriman. Bandingkan juga batas minimal pembelian dengan kapasitas penyimpanan.',
'PUBLIC',18,1,'[{"id": "umkm-pemasok", "prompt": "Berapa biaya per unit dari pemasok A?", "options": ["Rp5.100", "Rp4.500", "Rp4.900"], "correct_index": 0}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-promo',id,'umkm-promo','Ukur hasil promosi','Cek sisa penjualan setelah biaya variabel.',
'Biasanya 20 pesanan menyisakan Rp8.000 per pesanan atau Rp160.000. Selama promo ada 30 pesanan dengan sisa Rp5.000 per pesanan atau Rp150.000. Pesanan naik, tetapi total sisa turun Rp10.000.

Latihan hari ini
Bandingkan hari yang sama dalam dua minggu. Catat biaya iklan terpisah dan hitung jumlah pesanan untuk menyamai hasil awal.',
'PUBLIC',19,1,'[{"id": "umkm-promo", "prompt": "Berapa pesanan dengan sisa Rp5.000 untuk menyamai Rp160.000?", "options": ["30", "32", "35"], "correct_index": 1}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-pelanggan',id,'umkm-pelanggan','Ukur pelanggan yang kembali','Hitung orang unik agar transaksi berulang tidak terhitung ganda.',
'Dari 40 pelanggan baru bulan lalu, 10 kembali bulan ini. Walau mereka membuat 16 transaksi, jumlah orang yang kembali tetap 10. Tingkat kembali untuk kelompok ini 25%.

Latihan hari ini
Pilih satu kelompok pelanggan. Tawarkan pengingat sesuai izin pelanggan dan bandingkan jumlah orang yang kembali bulan depan.',
'PUBLIC',20,1,'[{"id": "umkm-pelanggan", "prompt": "Jika 15 dari 60 pelanggan kembali, berapa persentasenya?", "options": ["15%", "40%", "25%"], "correct_index": 2}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'umkm-layanan',id,'umkm-layanan','Tangani keluhan sampai selesai','Tetapkan penanggung jawab dan waktu tindak lanjut.',
'Pesanan pelanggan kurang satu barang. Dengarkan dulu, cocokkan struk dan isi pesanan, lalu tawarkan penyelesaian sesuai kebijakan toko. Sepakati kapan pelanggan mendapat kabar.

Latihan hari ini
Latih dua staf bergantian menjadi pembeli dan petugas. Catat masalah, solusi yang disetujui, petugas dan tenggat. Konfirmasi hasil sebelum menutup catatan.',
'PUBLIC',21,1,'[{"id": "umkm-layanan", "prompt": "Apa yang dilakukan setelah mendengar keluhan barang kurang?", "options": ["Cocokkan struk dan isi pesanan", "Langsung tutup catatan", "Abaikan sampai akhir bulan"], "correct_index": 0}]',100,
strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

