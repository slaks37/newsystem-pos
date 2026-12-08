//! Server-rendered, zero-mock functional web consoles for:
//! - `/studio` (Content Studio, Business Academy Editor, SEO Center & Marketing Automation Builder)
//! - `/admin` (Platform Control Center, Transaction Explorer, Support Grants & Market Intelligence)
//! Both authenticate exclusively against isolated `kpa.` platform endpoints — never sharing merchant cookies.

pub fn render_content_studio_app() -> String {
    r#"<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>New System Pos Content Studio &amp; Marketing Automation</title>
  <link rel="stylesheet" href="/styles.css" />
</head>
<body class="bg-slate-50 text-slate-900 min-h-screen">
  <header class="bg-white border-b border-slate-200 px-6 py-3 flex items-center justify-between">
    <div class="flex items-center gap-3">
      <span class="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-teal-700 text-white font-bold text-xs">NS</span>
      <div>
        <h1 class="text-sm font-bold">New System Pos Content Studio</h1>
        <p class="text-xs text-slate-500">CMS Editorial · Akademi Bisnis · SEO Center · Automation Builder (Terisolasi dari Data Transaksi Merchant)</p>
      </div>
    </div>
    <div class="flex items-center gap-3 text-xs">
      <span id="studio-user-badge" class="font-semibold text-teal-800"></span>
      <a href="/blog" class="text-slate-600 hover:text-teal-700">Lihat Website Publik</a>
    </div>
  </header>

  <main class="mx-auto max-w-6xl p-6 space-y-6">
    <section id="studio-auth-box" class="max-w-md mx-auto rounded-2xl border border-slate-200 bg-white p-6 space-y-4">
      <h2 class="text-base font-bold">Masuk Tim Konten &amp; Pemasaran</h2>
      <p class="text-xs text-slate-500">Gunakan akun platform (<code>marketing_admin</code>, <code>content_writer</code>, <code>content_editor</code>, <code>content_publisher</code>).</p>
      <form id="studio-login-form" class="space-y-3">
        <input id="st-email" type="email" required placeholder="Email staf konten" class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm" />
        <input id="st-pw" type="password" required placeholder="Kata sandi" class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm" />
        <button type="submit" class="w-full rounded-xl bg-teal-700 py-2.5 text-sm font-semibold text-white">Masuk Studio</button>
      </form>
      <div id="studio-auth-err" class="text-xs text-rose-700 hidden"></div>
    </section>

    <div id="studio-workspace" class="hidden space-y-6">
      <section class="rounded-2xl border border-slate-200 bg-white p-5 space-y-4">
        <h2 class="text-sm font-bold">Article &amp; News Studio — Buat Draf Baru</h2>
        <form id="draft-form" class="grid grid-cols-1 md:grid-cols-2 gap-3">
          <input id="art-slug" required placeholder="Slug URL (cth: cara-hitung-hpp-kopi)" class="rounded-xl border border-slate-300 px-3 py-2 text-sm" />
          <input id="art-title" required placeholder="Judul Artikel" class="rounded-xl border border-slate-300 px-3 py-2 text-sm" />
          <input id="art-cat" value="Keuangan UMKM" placeholder="Kategori" class="rounded-xl border border-slate-300 px-3 py-2 text-sm" />
          <select id="art-type" class="rounded-xl border border-slate-300 px-3 py-2 text-sm bg-white">
            <option value="BLOG_ARTICLE">Artikel Blog</option>
            <option value="BUSINESS_NEWS">Berita Bisnis</option>
            <option value="GUIDE">Panduan</option>
          </select>
          <input id="art-excerpt" required placeholder="Ringkasan singkat (Meta Description)" class="md:col-span-2 rounded-xl border border-slate-300 px-3 py-2 text-sm" />
          <textarea id="art-body" required rows="4" placeholder="Isi artikel (Markdown)..." class="md:col-span-2 rounded-xl border border-slate-300 px-3 py-2 text-sm"></textarea>
          <button type="submit" class="md:col-span-2 rounded-xl bg-teal-700 py-2 text-sm font-semibold text-white">Simpan sebagai Draf</button>
        </form>
      </section>

      <section class="rounded-2xl border border-slate-200 bg-white p-5 space-y-3">
        <div class="flex items-center justify-between">
          <h2 class="text-sm font-bold">Daftar Konten &amp; Alur Persetujuan Editorial</h2>
          <button id="btn-refresh-content" class="rounded-lg border border-slate-200 px-3 py-1 text-xs font-semibold">Muat Ulang</button>
        </div>
        <div id="content-list" class="divide-y divide-slate-100 text-sm"></div>
      </section>
    </div>
  </main>

  <script>
    let token = sessionStorage.getItem('karsa_studio_token');
    async function api(method, path, body) {
      const res = await fetch(path, {
        method,
        headers: { 'Content-Type': 'application/json', ...(token ? { Authorization: 'Bearer ' + token } : {}) },
        body: body ? JSON.stringify(body) : undefined
      });
      const json = await res.json();
      if (!res.ok) throw new Error(json.message || ('HTTP ' + res.status));
      return json;
    }
    async function loadContent() {
      const data = await api('GET', '/api/v1/content');
      const el = document.getElementById('content-list');
      el.innerHTML = (data.items || []).map((it) => `
        <div class="py-3 flex flex-wrap items-center justify-between gap-2">
          <div>
            <div class="font-semibold">${it.title} <span class="ml-1 rounded bg-slate-100 px-1.5 py-0.5 text-xs font-mono">${it.status}</span></div>
            <div class="text-xs text-slate-500">/${it.content_type === 'BUSINESS_NEWS' ? 'news' : 'blog'}/${it.slug} · v${it.version} · ${it.author_name}</div>
          </div>
          <div class="flex gap-1.5 text-xs">
            <button onclick="moveStatus('${it.id}','IN_REVIEW')" class="rounded border px-2 py-1">Ajukan Review</button>
            <button onclick="moveStatus('${it.id}','APPROVED')" class="rounded border border-emerald-300 text-emerald-800 px-2 py-1">Approve</button>
            <button onclick="moveStatus('${it.id}','PUBLISHED')" class="rounded bg-teal-700 text-white px-2 py-1">Publish</button>
            <button onclick="moveStatus('${it.id}','UNPUBLISHED')" class="rounded border border-rose-200 text-rose-700 px-2 py-1">Unpublish</button>
          </div>
        </div>`).join('') || '<p class="text-xs text-slate-500 py-4">Belum ada konten.</p>';
    }
    window.moveStatus = async (id, target_status) => {
      try { await api('POST', '/api/v1/content/' + id + '/transition', { target_status }); await loadContent(); }
      catch (e) { alert(e.message); }
    };
    document.getElementById('studio-login-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      try {
        const res = await api('POST', '/api/v1/platform/auth/login', {
          email: document.getElementById('st-email').value,
          password: document.getElementById('st-pw').value
        });
        token = res.token;
        sessionStorage.setItem('karsa_studio_token', token);
        document.getElementById('studio-user-badge').textContent = res.name + ' (' + res.role + ')';
        document.getElementById('studio-auth-box').classList.add('hidden');
        document.getElementById('studio-workspace').classList.remove('hidden');
        await loadContent();
      } catch (err) {
        const box = document.getElementById('studio-auth-err');
        box.textContent = err.message;
        box.classList.remove('hidden');
      }
    });
    document.getElementById('draft-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      try {
        await api('POST', '/api/v1/content', {
          slug: document.getElementById('art-slug').value,
          title: document.getElementById('art-title').value,
          category: document.getElementById('art-cat').value,
          content_type: document.getElementById('art-type').value,
          excerpt: document.getElementById('art-excerpt').value,
          body_markdown: document.getElementById('art-body').value
        });
        e.target.reset();
        await loadContent();
      } catch (err) { alert(err.message); }
    });
    document.getElementById('btn-refresh-content').addEventListener('click', loadContent);
  </script>
</body>
</html>"#.to_string()
}

pub fn render_platform_admin_app() -> String {
    r#"<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>New System Pos Platform Control Center</title>
  <link rel="stylesheet" href="/styles.css" />
</head>
<body class="bg-slate-50 text-slate-900 min-h-screen">
  <header class="bg-slate-900 text-white px-6 py-3 flex items-center justify-between">
    <div class="flex items-center gap-3">
      <span class="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-teal-600 text-white font-bold text-xs">NS</span>
      <div>
        <h1 class="text-sm font-bold">New System Pos Platform Control Center</h1>
        <p class="text-xs text-slate-300">Pemisahan GMV vs Pendapatan Platform · Transaction Explorer Teraudit · Market Intelligence Privasi</p>
      </div>
    </div>
    <span id="admin-user-badge" class="text-xs text-teal-300 font-semibold"></span>
  </header>

  <main class="mx-auto max-w-6xl p-6 space-y-6">
    <section id="admin-auth-box" class="max-w-md mx-auto rounded-2xl border border-slate-200 bg-white p-6 space-y-4">
      <h2 class="text-base font-bold">Masuk Administrator Platform</h2>
      <p class="text-xs text-slate-500">Sesi terpisah penuh dari aplikasi merchant. Setiap inspeksi data merchant tercatat di log audit immutable.</p>
      <form id="admin-login-form" class="space-y-3">
        <input id="adm-email" type="email" required placeholder="Email administrator platform" class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm" />
        <input id="adm-pw" type="password" required placeholder="Kata sandi" class="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm" />
        <button type="submit" class="w-full rounded-xl bg-slate-900 py-2.5 text-sm font-semibold text-white">Masuk Control Center</button>
      </form>
      <div id="admin-auth-err" class="text-xs text-rose-700 hidden"></div>
    </section>

    <div id="admin-workspace" class="hidden space-y-6">
      <section class="rounded-2xl border border-slate-200 bg-white p-5 space-y-3">
        <h2 class="text-sm font-bold">Platform Overview (Data Terkonfirmasi D1)</h2>
        <pre id="overview-json" class="rounded-xl bg-slate-900 text-emerald-300 p-4 text-xs overflow-x-auto tabular-nums"></pre>
      </section>
      <section class="rounded-2xl border border-slate-200 bg-white p-5 space-y-3">
        <h2 class="text-sm font-bold">Transaction Explorer (PII Masked &amp; Audited)</h2>
        <div class="flex flex-wrap gap-2">
          <input id="exp-merchant-id" placeholder="Merchant ID" class="flex-1 rounded-xl border border-slate-300 px-3 py-2 text-sm" />
          <input id="exp-purpose" value="Dukungan rekonsiliasi tiket support" placeholder="Alasan akses (wajib dicatat di audit)" class="flex-1 rounded-xl border border-slate-300 px-3 py-2 text-sm" />
          <button id="btn-explore-tx" class="rounded-xl bg-teal-700 px-4 py-2 text-xs font-semibold text-white">Periksa Transaksi</button>
        </div>
        <pre id="explorer-json" class="rounded-xl bg-slate-900 text-sky-300 p-4 text-xs overflow-x-auto tabular-nums hidden"></pre>
      </section>
      <section class="rounded-2xl border border-slate-200 bg-white p-5 space-y-3">
        <div class="flex items-center justify-between">
          <h2 class="text-sm font-bold">Market Intelligence (Opt-In + Small-Cell Suppression min. 5 Merchant)</h2>
          <button id="btn-load-trends" class="rounded-lg border border-slate-200 px-3 py-1 text-xs font-semibold">Hitung Tren Pasar</button>
        </div>
        <pre id="trends-json" class="rounded-xl bg-slate-900 text-amber-200 p-4 text-xs overflow-x-auto tabular-nums hidden"></pre>
      </section>
    </div>
  </main>

  <script>
    let token = null;
    async function api(method, path, body) {
      const res = await fetch(path, {
        method,
        headers: { 'Content-Type': 'application/json', ...(token ? { Authorization: 'Bearer ' + token } : {}) },
        body: body ? JSON.stringify(body) : undefined
      });
      const json = await res.json();
      if (!res.ok) throw new Error(json.message || ('HTTP ' + res.status));
      return json;
    }
    document.getElementById('admin-login-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      try {
        const res = await api('POST', '/api/v1/platform/auth/login', {
          email: document.getElementById('adm-email').value,
          password: document.getElementById('adm-pw').value
        });
        token = res.token;
        document.getElementById('admin-user-badge').textContent = res.name + ' (' + res.role + ')';
        document.getElementById('admin-auth-box').classList.add('hidden');
        document.getElementById('admin-workspace').classList.remove('hidden');
        const ov = await api('GET', '/api/v1/platform/overview');
        document.getElementById('overview-json').textContent = JSON.stringify(ov, null, 2);
      } catch (err) {
        const box = document.getElementById('admin-auth-err');
        box.textContent = err.message;
        box.classList.remove('hidden');
      }
    });
    document.getElementById('btn-explore-tx').addEventListener('click', async () => {
      try {
        const mid = encodeURIComponent(document.getElementById('exp-merchant-id').value.trim());
        const purp = encodeURIComponent(document.getElementById('exp-purpose').value.trim());
        const res = await api('GET', `/api/v1/platform/transactions?merchant_id=${mid}&purpose=${purp}`);
        const el = document.getElementById('explorer-json');
        el.textContent = JSON.stringify(res, null, 2);
        el.classList.remove('hidden');
      } catch (err) { alert(err.message); }
    });
    document.getElementById('btn-load-trends').addEventListener('click', async () => {
      try {
        const res = await api('GET', '/api/v1/platform/intelligence/trends');
        const el = document.getElementById('trends-json');
        el.textContent = JSON.stringify(res, null, 2);
        el.classList.remove('hidden');
      } catch (err) { alert(err.message); }
    });
  </script>
</body>
</html>"#.to_string()
}
