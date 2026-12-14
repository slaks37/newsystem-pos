INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'praktik-food_beverage',id,'praktik-food-beverage','Hitung margin satu menu',
       'Jumlahkan bahan dan kemasan untuk satu porsi.',
       'Kopi Rp3.000, susu Rp3.500, gula Rp500, es Rp300 dan kemasan Rp1.200 menghasilkan biaya langsung Rp8.500. Pada harga Rp20.000 tersisa Rp11.500 per gelas sebelum sewa, upah dan beban lain. Timbang bahan untuk sepuluh gelas lalu bagi sepuluh agar takaran lebih konsisten.',
       'PUBLIC',3,1,'[{"id": "praktik", "prompt": "Berapa biaya langsung satu gelas?", "options": ["Rp8.500", "Rp11.500", "Rp20.000"], "correct_index": 0}]',100,
       strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'praktik-retail',id,'praktik-retail','Jual dus dan satuan',
       'Tetapkan satuan terkecil untuk menjaga saldo stok.',
       'Jika satu dus berisi empat keping, catat stok dalam keping. Pembelian 100 dus berarti 400 keping. Saat pelanggan membeli dua dus dan tiga keping, keluarkan sebelas keping. Cantumkan jumlah dus pada catatan pengiriman.',
       'PUBLIC',4,1,'[{"id": "praktik", "prompt": "Berapa keping yang tersisa?", "options": ["397", "389", "392"], "correct_index": 1}]',100,
       strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'praktik-minimarket',id,'praktik-minimarket','Kapan memesan ulang?',
       'Bandingkan sisa stok dengan waktu tunggu pemasok.',
       'Susu terjual 12 kotak per hari. Pemasok perlu tiga hari. Tanpa stok cadangan, ambang pemesanan ulang adalah 36 kotak. Tambahkan enam kotak cadangan jika permintaan sering naik. Cek tanggal kedaluwarsa sebelum menambah pesanan.',
       'PUBLIC',5,1,'[{"id": "praktik", "prompt": "Berapa ambang dengan cadangan?", "options": ["30 kotak", "36 kotak", "42 kotak"], "correct_index": 2}]',100,
       strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'praktik-laundry',id,'praktik-laundry','Serah terima tanpa tertukar',
       'Pasangkan nomor nota dengan tag setiap tas.',
       'Timbang dan hitung jumlah potong bersama pelanggan. Catat kondisi awal dan tenggat. Pasang tag yang sama dengan nota. Jika isi tas berbeda dari catatan, pisahkan dahulu dan periksa riwayat pengerjaan sebelum menyerahkan cucian.',
       'PUBLIC',6,1,'[{"id": "praktik", "prompt": "Nota menyebut 12 potong dan tas berisi 11. Apa langkah pertama?", "options": ["Serahkan segera", "Pisahkan dan periksa selisih", "Ubah jumlah di nota"], "correct_index": 1}]',100,
       strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'praktik-carwash',id,'praktik-carwash','Ukur kapasitas jalur cuci',
       'Cari sumber antrean sebelum menambah alat.',
       'Dua jalur dengan waktu cuci 30 menit per mobil bisa melayani paling banyak empat mobil per jam tanpa jeda. Catat waktu tunggu dan waktu pengerjaan terpisah. Jika jalur kosong ketika antrean panjang, cek ketersediaan petugas dan alat.',
       'PUBLIC',7,1,'[{"id": "praktik", "prompt": "Berapa kapasitas teoretis dua jalur per jam?", "options": ["Dua mobil", "Empat mobil", "Enam mobil"], "correct_index": 1}]',100,
       strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'praktik-salon',id,'praktik-salon','Atur durasi dan komisi',
       'Sisakan waktu persiapan di antara jadwal.',
       'Layanan 45 menit yang dimulai pukul 14.40 selesai pukul 15.25. Tambahkan sepuluh menit untuk menyiapkan kursi. Jika stylist memiliki janji pukul 15.00, tawarkan stylist lain. Untuk harga layanan Rp50.000 dan komisi 40%, catat komisi Rp20.000.',
       'PUBLIC',8,1,'[{"id": "praktik", "prompt": "Pukul berapa kursi siap dipakai kembali?", "options": ["15.35", "15.25", "15.00"], "correct_index": 0}]',100,
       strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;
