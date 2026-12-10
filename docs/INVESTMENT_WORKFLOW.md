# Pengajuan dan penelaahan kemitraan

Pemilik usaha mengisi tujuan, kebutuhan dan hasil yang diharapkan di `/app/partnership`. Pengajuan dimulai sebagai draf privat. Pemilik dapat mengirim, melengkapi informasi saat diminta, melihat status, atau menarik pengajuan. Penerimaan baru diatur oleh `PARTNERSHIP_INTAKE_ENABLED`. Staging privat mengaktifkannya untuk pengujian. Nilai default menutup penerimaan.

## Penelaahan internal

- Pemilik platform menugaskan peninjau aktif dengan autentikator yang sudah terdaftar. Peninjau hanya membuka kasus yang ditugaskan melalui `/capital` dan sesi platform. Sesi perlu verifikasi autentikator yang masih berlaku.
- Peninjau dapat memulai penelaahan, meminta informasi tambahan, melanjutkan wawancara atau penelaahan lanjutan, mencatat rekomendasi, atau mengakhiri penelaahan. Penutupan rekomendasi dilakukan pemilik platform.
- Pemohon melihat pesan untuk usaha dan riwayat status. Catatan tim tersedia di ruang penelaahan. Perubahan status, penugasan, serta akses ringkasan tercatat di log.

## Persetujuan berbagi data

Pemilik memilih peninjau, cakupan ringkasan Growth Score atau keuangan, dan masa izin 1–90 hari. Persetujuan menyimpan tujuan, penerima, kategori data, versi kebijakan dan waktu. Perubahan penugasan, penarikan atau penutupan kasus mencabut izin. Pemilik juga dapat mencabut izin dari POS. Sistem memeriksa izin sebelum setiap akses dan mencatatnya pada saat ringkasan dibaca.

Ringkasan berasal dari snapshot Growth Score yang disimpan pemilik. Kategori Growth Score meliputi skor, cakupan, versi, dan periode. Kategori keuangan meliputi omzet bersih, HPP, biaya, dan jumlah transaksi periode tersebut. Detail penjualan dan kontak pelanggan tetap di POS.

## Tahap berikutnya

Pembukaan program eksternal memerlukan persetujuan bisnis dan legal. Tahap lanjutan meliputi kebijakan dokumen sensitif, persetujuan investasi, perjanjian dan pemantauan portofolio. Proses modal memerlukan otorisasi terpisah. POS tetap gratis bagi semua pemilik usaha.

[Data Governance](DATA_GOVERNANCE.md) · [Master Implementation Plan](MASTER_IMPLEMENTATION_PLAN.md)
