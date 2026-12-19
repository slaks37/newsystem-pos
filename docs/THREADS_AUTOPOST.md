# Threads autopost + media/video

Autopost Threads resmi untuk akun sendiri `@socio_line` lewat Threads API,
dengan antrean persisten di Worker (tabel `threads_autopost_jobs`), token
terenkripsi at-rest, dan QA gate yang sama dengan Blog MCP (aset fitur asli,
voiceover + subtitle untuk video, anti ilustrasi-slop).

## Prasyarat Meta (sekali, oleh pemilik)

1. Buat Meta app dengan use case **Threads**; tambahkan produk Threads.
2. Scope: `threads_basic`, `threads_content_publish`.
3. Tambahkan akun `@socio_line` sebagai **Threads Tester** dan terima
   undangannya dari akun itu. Untuk akun sendiri sebagai tester, **App
   Review tidak diperlukan**.
4. Redirect URI OAuth persis:
   `https://pos.newsystem.space/api/threads/oauth/callback`
5. Callback deauthorize: `https://pos.newsystem.space/api/threads/deauthorize`
   Callback data deletion: `https://pos.newsystem.space/api/threads/data-deletion`
   (keduanya diverifikasi dengan HMAC `signed_request` memakai app secret).

## Konfigurasi Worker

Secret (jangan pernah dibagikan di chat):

- `THREADS_APP_SECRET` — app secret Meta.
- `TOKEN_ENCRYPTION_KEY` — ≥32 karakter acak; kunci AES-256-GCM token
  Threads at-rest (ciphertext di `threads_accounts`, tidak pernah plaintext).
- `ADMIN_API_TOKEN` — ≥32 karakter acak; header `X-Admin-Token` untuk
  endpoint operator (enqueue/status/dispatch/upload media/registry aset).
  Alternatifnya Bearer sesi platform (login + MFA) berperan penerbit.

Var (sudah di `wrangler.jsonc`, isi `THREADS_APP_ID`):

- `THREADS_APP_ID`, `THREADS_REDIRECT_URI`,
  `THREADS_EXPECTED_USERNAME=socio_line` (callback menolak akun lain),
  `BLOG_MCP_MUSE_ENABLED`, `BLOG_MCP_PUBLISH_DAILY_LIMIT`,
  `CONTENT_FORMAT_SCHEDULE`.

R2: buat bucket `newsystem-pos-media` sebelum deploy
(`wrangler r2 bucket create newsystem-pos-media`); binding `MEDIA` sudah
dideklarasikan di `wrangler.jsonc`. Tanpa bucket, upload media menjawab 503
`MEDIA_NOT_CONFIGURED` dan tidak ada yang terposting.

## Hubungkan akun

1. `GET /api/threads/oauth/start` dengan `X-Admin-Token` (atau Bearer
   platform penerbit) → `authorize_url` (state sekali pakai, 10 menit).
2. Buka URL itu, masuk sebagai `@socio_line`, setujui.
3. Callback menukar code → token jangka pendek → token jangka panjang
   60 hari (`th_exchange_token`), memverifikasi username, mengenkripsi, dan
   menyimpan. Cron `*/5` me-refresh token (`th_refresh_token`) bila umur
   ≥24 jam dan kedaluwarsa <7 hari atau refresh terakhir >24 jam lalu.
4. Deauthorize/data-deletion mencabut token dan mem-pause antrean
   (`paused_auth`); job lanjut otomatis setelah akun dihubungkan ulang.

## Antrean + state machine

`POST /api/threads/jobs` (operator) menerima:

```json
{
  "caption": "Siapa di sini yang sudah malas catat stok opname? … (≤500 karakter)",
  "format": "carousel",
  "scenario_key": "stock_opname__malas-opname__carousel",
  "slot": "2026-12-20T07:00+07:00",
  "feature_keys": ["stock_opname"],
  "qa": {"claims_checked": true, "tutorial_terms_checked": true, "sources_checked": true,
         "feature_assets_checked": true, "no_fake_ui": true},
  "media": [{"media_id": "<id dari upload media>", "kind": "image"}]
}
```

- `idempotency_key` opsional; bawaan = hash slot+caption+hash media.
  Enqueue ulang dengan key sama mengembalikan job yang sama.
- `scenario_key` yang sama dengan job terakhir ditolak (rotasi skenario,
  tidak mengulang berurutan). Lihat matriks skenario di docs/BLOG_MCP.md.
- Media: carousel 2–20 slide JPEG/PNG ≤8MB; satu gambar; atau satu video
  MP4/MOV (Reels) dengan `cover_media_id`. `media_id` harus ada di registry
  media dan menjadi publik (`/media/{id}` HTTPS) karena Threads mengambil
  URL publik. URL HTTPS eksternal juga diterima untuk gambar.
- Video (`format: "reels_video"`) wajib QA voiceover: `voiceover_present`,
  `voiceover_clear`, `subtitles_present`, `not_illustration_slideshow`,
  `real_feature_scenes`, `cover_checked`, `duration_checked` — semuanya
  true. Tanpa voiceover jelas / hanya slideshow ilustrasi = ditolak.
- QA gate aset fitur asli berlaku sama seperti publish blog: feature_key
  tanpa screenshot/rekaman asli terverifikasi → job ditahan (409).
- Job menyimpan `format`, `scenario_key`, `asset_ids`,
  `voiceover_status`, `subtitle_status`, `feature_keys`, `qa_json`.

State: `queued → validating → creating_children → children_ready →
creating_parent → parent_ready → publishing → published`, dengan
`retryable_failed`, `terminal_failed`, `quota_deferred`, `paused_auth`,
`unknown_publish`. Dispatcher cron `*/5` mengklaim job jatuh tempo dengan
lease, mengecek kuota (`threads_publishing_limit`, 250 post/24 jam),
membuat container anak per slide (`media_type=IMAGE`,
`is_carousel_item=true`), polling sampai `FINISHED` (container kedaluwarsa
24 jam; anak yang ERROR/EXPIRED dibuat ulang), membuat container induk
`CAROUSEL` (atau container tunggal IMAGE/VIDEO/TEXT; video memakai
`video_url` + `cover_url`), polling, lalu `threads_publish`. Semua id
container dipersist sebelum langkah berikutnya, jadi restart Worker
melanjutkan, bukan mengulang.

Ambiguitas publish: state `publishing` dipersist sebelum panggilan; timeout
transport pada `threads_publish` → `unknown_publish` dan **tidak** diposting
ulang otomatis. Periksa akun Threads, lalu
`POST /api/threads/jobs/{id}/retry {"confirm_not_published": true}` hanya
bila benar-benar belum tayang. Retry biasa untuk
`retryable_failed`/`quota_deferred`/`paused_auth`/`terminal_failed` tanpa
konfirmasi itu.

Status: `GET /api/threads/jobs`, `GET /api/threads/jobs/{id}`,
`POST /api/threads/dispatch` (jalankan dispatcher sekarang, untuk uji).

## Jadwal format (WIB)

07.00–21.00, satu slot per jam — carousel 07/09/11/13/15/17/19/21,
Reels/video 08/10/12/14/16/18/20 (var `CONTENT_FORMAT_SCHEDULE`). Threads
dan blog mengikuti format slot; blog selalu artikel + video embed bila ada.
Scheduler eksternal (automation Muse) yang membuat konten per slot dan
mengantre job; Worker yang menjamin pengiriman, kuota, dan anti-duplikat.

## Urutan rilis

1. Buat bucket R2 `newsystem-pos-media`.
2. Jalankan migrasi 0041 di D1 utama.
3. Set secret `THREADS_APP_SECRET`, `TOKEN_ENCRYPTION_KEY`,
   `ADMIN_API_TOKEN` (+ secret Blog MCP lama) dan var `THREADS_APP_ID`.
4. Deploy Worker; verifikasi `GET /api/v1/feature-assets` dan upload media
   uji (belum publik) + `GET /media/{id}` setelah dibuat publik.
5. Rekam screenshot/rekaman fitur asli dari aplikasi, unggah, daftarkan di
   `POST /api/v1/feature-assets` dengan `verified: true`.
6. Hubungkan Threads (oauth/start → setujui sebagai @socio_line).
7. Enqueue satu job uji tanpa klaim fitur, dispatch manual, verifikasi
   tayang + `published_url`, baru aktifkan jadwal per slot dan
   `BLOG_MCP_MUSE_ENABLED=true`.
