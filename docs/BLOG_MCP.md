# MCP editorial New System POS

Blog MCP (`/api/blog-mcp`) melayani dua klien OAuth dengan hak berbeda:

| Klien | Client ID | Auth | Scope | Tool |
| --- | --- | --- | --- | --- |
| ChatGPT | `new-system-blog` | client secret + pairing key | `blog:draft` saja | `blog_guide`, `list_posts`, `feature_assets`, `create_draft` |
| Muse | `new-system-blog-muse` | public PKCE + login platform & MFA | `blog:draft`, `blog:publish` | semua di atas + `publish_post`, `unpublish_post`, `attach_video` |

Grant Muse diikat ke `platform_user_id` + `client_id` + scopes (migrasi 0041).
Tidak ada pairing key untuk Muse: halaman otorisasi meminta login platform
(email, kata sandi, kode autentikator MFA) lewat alur yang sudah ada, token
Bearer hanya disimpan di memori halaman, lalu persetujuan di-POST ke
`/api/blog-mcp/oauth/approve`. Scope hanya diberikan bila peran pengguna saat
itu mengizinkan (`blog:draft`: owner/marketing admin/content editor/content
writer; `blog:publish`: owner/marketing admin/content editor/content
publisher), dan peran dicek ulang setiap publish/unpublish/attach.

Kill switch Muse: var Worker `BLOG_MCP_MUSE_ENABLED` (default `false`).
Selama bukan `true`, otorisasi, penukaran token, dan token Muse yang masih
berlaku ditolak. ChatGPT tidak terpengaruh; kill switch ChatGPT tetap
menghapus secret `BLOG_MCP_CLIENT_SECRET`. Cabut grant individual dengan
mengisi `revoked_at` pada baris `blog_mcp_grants` terkait.

## Publish langsung yang aman

- `list_posts` mengembalikan `id`, `version`, `published_at`, `has_video`.
- `create_draft` menerima `idempotency_key` dan mengembalikan `version: 1`.
- `publish_post`/`unpublish_post` wajib `{id, expected_version,
  idempotency_key}`; hanya `content_type='BLOG_ARTICLE'`; CAS pada
  `version` + status + revisi di dalam batch atomik bersama baris
  `blog_mcp_operations` (unik per client+user+tool+key, `request_hash`
  mendeteksi pemakaian ulang key dengan payload berbeda, `result_json`
  diputar ulang untuk retry) dan `blog_mcp_audit_logs` append-only
  (trigger menolak UPDATE/DELETE).
- Batas publish per grant: `BLOG_MCP_PUBLISH_DAILY_LIMIT` (default 24 per
  24 jam bergulir).
- Publish langsung dari DRAFT/IN_REVIEW/REVISION_REQUIRED/APPROVED/
  SCHEDULED/UNPUBLISHED; unpublish hanya dari PUBLISHED.

## Kebenaran produk (wajib akurat di konten)

- **Foto menu** → produk/menu terdaftar otomatis di POS; periksa nama dan
  harga lalu simpan; stok awal 0.
- **Foto nota kulakan** → item terdeteksi → **wajib konfirmasi** (pemasok,
  padankan produk, nomor nota) → stok ter-update. Jangan pernah mengklaim
  stok berubah tanpa konfirmasi.

## Aset fitur asli + QA gate anti-slop

Aturan pemilik: bila narasi/scene/slide membutuhkan fitur asli, wajib memakai
screenshot/rekaman fitur asli NewSystem POS — bukan ilustrasi UI generik atau
screenshot palsu. Carousel, video, dan blog memakai aset yang sama dari
registry `feature_assets` (`feature_key`, `media_id`/`file_path`,
`asset_kind` screenshot|recording, `source`, `verified_at`, `verified_by`,
`sha256`).

- `GET /api/v1/feature-assets` — daftar registry + status per feature_key
  dikenal: `menu_photo_to_products`, `receipt_photo_stock`,
  `offline_cashier`, `stock_opname`, `hpp_calculator`,
  `team_roles_outlets`.
- `POST /api/v1/feature-assets` — registrasi aset (operator penerbit/admin:
  Bearer platform atau header `X-Admin-Token`). `verified: true` hanya
  setelah manusia memastikan aset benar-benar menampilkan fitur asli.
- Tool MCP `feature_assets` membaca aset terverifikasi.
- QA gate di `publish_post`, `attach_video`, dan enqueue Threads: konten
  mendeklarasikan `feature_keys` + atestasi `qa`
  (`claims_checked`, `tutorial_terms_checked`, `sources_checked`, `feature_assets_checked`,
  `no_fake_ui` semuanya true; `feature_keys` kosong hanya bila
  `qa.no_feature_claims=true`). Frasa fitur di materi (mis. "foto menu",
  "foto nota", "stok opname", "kasir offline", "hitung HPP", "peran tim")
  yang tidak dideklarasikan, atau feature_key tanpa aset terverifikasi,
  membuat operasi **ditahan** (409) — bukan diganti ilustrasi.
- Atestasi QA + asset id yang menopang dicatat di audit log.

Status aset saat ini: repo/site **belum** memiliki screenshot/rekaman fitur
asli (hanya foto editorial pasar, ilustrasi cinematic, dan demo simulasi di
`demo.js` — ketiganya bukan UI asli dan tidak boleh dipakai sebagai bukti
fitur). Pemilik sudah menyediakan rekaman tutorial panjang aplikasi asli
(vertikal, dengan audio) di luar repo: itu sumber aset fitur asli utama,
tetapi **jangan diterbitkan utuh** — potong per bagian/scene/skenario
menjadi klip pendek, tambahkan voiceover + subtitle per klip, unggah tiap
klip/screenshot scene lewat endpoint media, lalu daftarkan + verifikasi per
feature_key. Registry mulai kosong; feature_key tanpa klip terverifikasi
masih harus direkam dari aplikasi sebelum konten yang mengklaim fitur itu
bisa publish. Konten tanpa klaim fitur tetap bisa publish dengan
`qa.no_feature_claims=true`.

## Video: voiceover + subtitle wajib, host sendiri

Satu video vertikal 9:16, 15–30 detik per topik (hook 2 detik pertama,
awareness, demo fitur asli, solusi, CTA + tagline "NewSystem POS temenin
bisnismu dari nol sampai jadi brand, gratis") untuk Reels IG + Threads +
embed blog.

- **Voiceover bahasa Indonesia yang jelas WAJIB** dan subtitle wajib.
  Video yang hanya slideshow ilustrasi tanpa voiceover = gagal QA.
- Scene fitur wajib screenshot/rekaman asli; QA menolak ilustrasi UI
  generik/screenshot palsu.
- Unggah: `POST /api/v1/media/upload?kind=video&content_type=video/mp4&width=1080&height=1920&duration_seconds=24`
  (body biner mentah; operator draft/publish atau `X-Admin-Token`). Poster:
  `kind=poster&content_type=image/jpeg`. Byte disimpan di R2 binding
  `MEDIA` (bucket `newsystem-pos-media`); metadata di `media_assets`.
  Blog meng-host video sendiri — bukan tautan eksternal.
- Sajikan publik: `GET /media/{id}` (hanya `public=1`; mendukung Range/206
  untuk pemutaran video). Media menjadi publik saat dilampirkan ke artikel,
  didaftarkan sebagai aset fitur, atau diantre ke Threads.
- `attach_video {content_id, media_id, poster_media_id, transcript,
  idempotency_key, feature_keys, qa}` (scope `blog:publish`). QA video
  wajib true: `voiceover_present`, `voiceover_clear`, `subtitles_present`,
  `not_illustration_slideshow`, `real_feature_scenes`, `cover_checked`,
  `duration_checked`, plus atestasi QA umum. Artikel blog merender
  `<video controls poster>` + transkrip yang dapat dibuka.

## Matriks skenario + rotasi format terjadwal

Automation mengeksplorasi semua fitur bergantian terus-menerus:
**fitur × pain point/berita aktual × format**. Fitur: foto menu, foto nota
kulakan, kasir offline, stok opname, HPP/biaya, peran tim/outlet,
produk/stok/pelanggan satu tempat, gratis/multi-outlet.
`scenario_key = feature_key + sudut pain point + format` (mis.
`receipt_photo_stock__kulakan-manual-selisih__reels_video`). Dedupe:
skenario yang sama tidak boleh berurutan — antrean Threads menolak
`scenario_key` yang sama dengan job terakhir, dan `idempotency_key`
mencegah slot yang sama terkirim dua kali.

Jadwal format eksplisit 07.00–21.00 WIB, satu slot per jam (var
`CONTENT_FORMAT_SCHEDULE`):

- **Carousel**: 07.00, 09.00, 11.00, 13.00, 15.00, 17.00, 19.00, 21.00
- **Reels/video**: 08.00, 10.00, 12.00, 14.00, 16.00, 18.00, 20.00

Threads dan blog mengikuti format slot itu; blog selalu artikel, dengan
video embed bila slot video atau video tersedia. Struktur konten: hook
pertanyaan relatable → awareness pain point → solusi → fitur asli yang
menyelesaikan → CTA coba gratis + tagline.

## Sambungkan ChatGPT (tidak berubah)

OAuth untuk `https://pos.newsystem.space/api/blog-mcp`, client ID
`new-system-blog`, scope `blog:draft`. Callback ChatGPT didaftarkan sebagai
var `BLOG_MCP_REDIRECT_URI`. Secret Worker (masing-masing ≥32 karakter,
acak, independen): `BLOG_MCP_CLIENT_SECRET` (di pengaturan OAuth ChatGPT)
dan `BLOG_MCP_PAIRING_KEY` (hanya di halaman otorisasi). ChatGPT tetap
draft-only; publikasi dari ChatGPT tidak tersedia.

## Sambungkan Muse

- Endpoint MCP: `https://pos.newsystem.space/api/blog-mcp`
- Client ID: `new-system-blog-muse` (public PKCE, `none`, tanpa secret)
- Scope: `blog:draft blog:publish`
- Resource: `https://pos.newsystem.space/api/blog-mcp`
- Callback persis: `https://agent.meta.ai/api/hatch/oauth/callback`,
  `https://muse.ai/api/hatch/oauth/callback`
- Prasyarat: migrasi 0041 terpasang, Worker ter-deploy, dan
  `BLOG_MCP_MUSE_ENABLED=true`. Saat otorisasi, masuk dengan akun platform
  + MFA dan setujui. Tidak ada pairing key yang perlu dibagikan.

Urutan rilis: buat bucket R2 `newsystem-pos-media` → jalankan migrasi 0041
→ deploy Worker → set secret/var (lihat docs/THREADS_AUTOPOST.md) → aktifkan
`BLOG_MCP_MUSE_ENABLED=true` → hubungkan Muse → verifikasi `blog_guide`,
`list_posts`, `feature_assets`, draf uji, lalu publish uji pada artikel
tanpa klaim fitur sebelum mengandalkan autopublish fitur.

## Verifikasi

`tests/integration/blog_mcp.mjs` (Worker lokal `127.0.0.1:8808`) mencakup
alur ChatGPT lama, halaman login Muse, penolakan pairing key lama, scope
publish, idempotency, CAS `expected_version`, QA gate aset fitur, dan
publish/unpublish. `tests/integration/threads_autopost.mjs` mencakup
enqueue/QA/dedupe tanpa memposting ke Threads sungguhan.

## Sumber klip asli: tutorial panjang pemilik

Pemilik menyediakan rekaman tutorial panjang fitur asli NewSystem POS
(±18:38, 900×1600 vertikal 9:16, H.264 + audio AAC, di luar repo) dan
mengizinkan pemakaiannya **dipotong per bagian/scene/skenario** menjadi
Shorts/Reels pendek serta A/B testing berbagai model video. Video panjang
utuh tidak boleh diterbitkan sebagai satu konten.

Pipeline: indeks scene dulu (`feature_asset_scenes`: `feature_key`,
`source_video`, `start_ms`, `end_ms`, `transcript`, `scenario_key`,
`sensitive_data_qa`), lalu potong klip/screenshot scene, tambahkan voiceover
+ subtitle per klip, unggah lewat endpoint media, dan daftarkan sebagai
`feature_assets` dengan `source_video`, `start_ms`, `end_ms`,
`variant_key`, `experiment_id`, `metrics_json`. Library klip/screenshot
turunan ini dipakai bersama oleh carousel, Reels, Threads, dan blog dalam
rotasi format terjadwal.

QA data sensitif wajib sebelum verifikasi: nama, email, nomor telepon,
omzet, atau data pelanggan yang terlihat di layar harus diblur, dipotong
keluar frame, atau scene-nya ditolak (`sensitive_data_qa`:
clean|blurred|cropped|rejected).

Varian A/B (hook, voiceover, cover, durasi) dicatat dengan `variant_key` +
`experiment_id`; metrik pemenang di `content_metrics`: views, watch
time/retention, likes, comments, shares, saves, dan klik CTA bila tersedia.

Video tutorial ini juga sarana belajar Stacy tentang NewSystem POS:
indeks/katalog fitur dari video adalah sumber kebenaran konten dan QA —
alur, istilah UI persis, manfaat, dan langkah konfirmasi. Konten/QA wajib
mengikuti istilah dan urutan langkah di video
(`qa.tutorial_terms_checked=true` hanya setelah dicocokkan); bila klaim
bertentangan dengan video atau repo, konten ditahan sampai diperbaiki.
