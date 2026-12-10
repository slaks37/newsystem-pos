//! Server-rendered, zero-mock functional web consoles for:
//! - `/studio` (Content Studio, Business Academy Editor, SEO Center & Marketing Automation Builder)
//! - `/admin` (Platform Control Center, Transaction Explorer, Support Grants & Market Intelligence)
//! - `/capital` (Partnership intake and consent-bound reviewer workspace)
//! All authenticate against isolated platform endpoints.

pub fn render_content_studio_app() -> String {
    r#"<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>New System POS Content Studio &amp; Marketing Automation</title>
  <link rel="stylesheet" href="/styles.css" />
</head>
<body class="bg-slate-50 text-slate-900 min-h-screen">
  <header class="bg-white border-b border-slate-200 px-6 py-3 flex items-center justify-between">
    <div class="flex items-center gap-3">
      <span class="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-teal-700 text-white font-bold text-xs">NS</span>
      <div>
        <h1 class="text-sm font-bold">New System POS Content Studio</h1>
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
      <!-- PLATFORM_LOGIN -->
      <div id="studio-auth-err" class="text-xs text-rose-700 hidden"></div>
    </section>

    <div id="studio-workspace" class="hidden space-y-6">
      <button id="platform-logout" type="button" class="rounded border bg-white px-3 py-1 text-sm">Keluar</button>
      <!-- HOMEPAGE_EDITOR -->
      <!-- GROWTH_GUIDE -->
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
    /* PLATFORM_SESSION */
    function node(tag, text, className) {
      const element = document.createElement(tag);
      element.className = className;
      element.textContent = text;
      return element;
    }
    async function loadContent() {
      const data = await api('GET', '/api/v1/content');
      const list = byId('content-list');
      list.replaceChildren();
      for (const item of data.items || []) {
        if (item.content_type === 'LANDING_PAGE' && ['website-beranda','growth-score-guide'].includes(item.slug)) continue;
        const row = node('div', '', 'py-3 flex flex-wrap items-center justify-between gap-2');
        const metadata = document.createElement('div');
        metadata.append(
          node('div', item.title + ' · ' + item.status, 'font-semibold'),
          node('div', '/' + (item.content_type === 'BUSINESS_NEWS' ? 'news' : 'blog') + '/' + item.slug + ' · v' + item.version + ' · ' + item.author_name, 'text-xs text-slate-500'),
        );
        const actions = node('div', '', 'flex gap-1.5 text-xs');
        for (const [target_status, label] of [
          ['IN_REVIEW', 'Ajukan tinjauan'], ['APPROVED', 'Setujui'],
          ['PUBLISHED', 'Terbitkan'], ['UNPUBLISHED', 'Tarik dari publikasi'],
        ]) {
          const button = node('button', label, 'rounded border px-2 py-1');
          button.type = 'button';
          button.addEventListener('click', async () => {
            try {
              await api('POST', '/api/v1/content/' + encodeURIComponent(item.id) + '/transition', { target_status });
              await loadContent();
            } catch (err) { alert(err.message); }
          });
          actions.append(button);
        }
        row.append(metadata, actions);
        list.append(row);
      }
      if (!list.children.length) list.append(node('p', 'Belum ada konten.', 'text-xs text-slate-500 py-4'));
    }
    /* HOMEPAGE_EDITOR */
    /* GROWTH_GUIDE */
    bindPlatformLogin('studio', async (session) => {
      await Promise.all([loadContent(), loadHomepage(session.role), loadGrowthGuide(session.role)]);
      byId('studio-user-badge').textContent = session.name;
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
</html>"#
        .replace("<!-- PLATFORM_LOGIN -->", include_str!("console/login.html"))
        .replace("/* PLATFORM_SESSION */", include_str!("console/platform-session.js"))
        .replace("<!-- HOMEPAGE_EDITOR -->", include_str!("console/homepage-editor.html"))
        .replace("/* HOMEPAGE_EDITOR */", include_str!("console/homepage-editor.js"))
        .replace("<!-- GROWTH_GUIDE -->", include_str!("console/growth-guide.html"))
        .replace("/* GROWTH_GUIDE */", include_str!("console/growth-guide.js"))
}

pub fn render_platform_admin_app() -> String {
    r#"<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>New System POS Platform Control Center</title>
  <link rel="stylesheet" href="/styles.css" />
</head>
<body class="bg-slate-50 text-slate-900 min-h-screen">
  <header class="bg-slate-900 text-white px-6 py-3 flex items-center justify-between">
    <div class="flex items-center gap-3">
      <span class="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-teal-600 text-white font-bold text-xs">NS</span>
      <div>
        <h1 class="text-sm font-bold">New System POS Platform Control Center</h1>
        <p class="text-xs text-slate-300">Pemisahan GMV vs Pendapatan Platform · Transaction Explorer Teraudit · Market Intelligence Privasi</p>
      </div>
    </div>
    <div class="flex flex-wrap items-center gap-3 text-xs">
      <a class="text-teal-300 underline" href="/capital">Penelaahan kemitraan</a>
      <span id="admin-user-badge" class="text-teal-300 font-semibold"></span>
    </div>
  </header>

  <main class="mx-auto max-w-6xl p-6 space-y-6">
    <section id="admin-auth-box" class="max-w-md mx-auto rounded-2xl border border-slate-200 bg-white p-6 space-y-4">
      <h2 class="text-base font-bold">Masuk Administrator Platform</h2>
      <p class="text-xs text-slate-500">Sesi terpisah penuh dari aplikasi merchant. Setiap inspeksi data merchant tercatat di log audit immutable.</p>
      <!-- PLATFORM_LOGIN -->
      <div id="admin-auth-err" class="text-xs text-rose-700 hidden"></div>
    </section>

    <div id="admin-workspace" class="hidden space-y-6">
      <button id="platform-logout" type="button" class="rounded border bg-white px-3 py-1 text-sm">Keluar</button>
      <!-- GROWTH_RULE_EDITOR -->
      <section class="rounded-2xl border border-slate-200 bg-white p-5 space-y-3">
        <h2 class="text-sm font-bold">Platform Overview (Data Terkonfirmasi D1)</h2>
        <pre id="overview-json" class="rounded-xl bg-slate-900 text-emerald-300 p-4 text-xs overflow-x-auto tabular-nums"></pre>
      </section>
      <section class="rounded-2xl border border-slate-200 bg-white p-5 space-y-3">
        <h2 class="text-sm font-bold">Transaction Explorer (PII Masked &amp; Audited)</h2>
        <div class="flex flex-wrap gap-2">
          <input id="exp-merchant-id" placeholder="Merchant ID" class="flex-1 rounded-xl border border-slate-300 px-3 py-2 text-sm" />
          <input id="exp-purpose" placeholder="Alasan akses (wajib dicatat di audit)" class="flex-1 rounded-xl border border-slate-300 px-3 py-2 text-sm" />
          <button id="btn-explore-tx" class="rounded-xl bg-teal-700 px-4 py-2 text-xs font-semibold text-white">Periksa Transaksi</button>
        </div>
        <div id="explorer-results" class="flex flex-wrap gap-2 text-sm"></div>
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
    /* PLATFORM_SESSION */
    /* GROWTH_RULE_EDITOR */
    bindPlatformLogin('admin', async (session) => {
      const overview = await api('GET', '/api/v1/platform/overview');
      byId('admin-user-badge').textContent = session.name;
      byId('overview-json').textContent = JSON.stringify(overview, null, 2);
      await loadScoreRules(session.role);
    });
    document.getElementById('btn-explore-tx').addEventListener('click', async () => {
      try {
        const mid = encodeURIComponent(document.getElementById('exp-merchant-id').value.trim());
        const purp = encodeURIComponent(document.getElementById('exp-purpose').value.trim());
        const res = await api('GET', `/api/v1/platform/transactions?merchant_id=${mid}&purpose=${purp}`);
        const el = document.getElementById('explorer-json');
        el.textContent = JSON.stringify(res, null, 2);
        el.classList.remove('hidden');
        const results = byId('explorer-results');
        results.replaceChildren();
        for (const transaction of res.transactions) {
          const button = document.createElement('button');
          button.type = 'button';
          button.className = 'rounded border px-2 py-1';
          button.textContent = 'Lihat struk ' + transaction.receipt_number;
          button.addEventListener('click', async () => {
            try {
              const detail = await api('GET', '/api/v1/platform/transactions/' + encodeURIComponent(transaction.id) + '?merchant_id=' + mid + '&purpose=' + purp);
              el.textContent = JSON.stringify(detail, null, 2);
            } catch (err) { alert(err.message); }
          });
          results.append(button);
        }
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
</html>"#
        .replace("<!-- PLATFORM_LOGIN -->", include_str!("console/login.html"))
        .replace("/* PLATFORM_SESSION */", include_str!("console/platform-session.js"))
        .replace("<!-- GROWTH_RULE_EDITOR -->", include_str!("console/growth-rule-editor.html"))
        .replace("/* GROWTH_RULE_EDITOR */", include_str!("console/growth-rule-editor.js"))
}

pub fn render_capital_app() -> String {
    include_str!("console/capital.html")
        .replace(
            "<!-- PLATFORM_LOGIN -->",
            include_str!("console/login.html"),
        )
        .replace(
            "/* PLATFORM_SESSION */",
            include_str!("console/platform-session.js"),
        )
        .replace("/* CAPITAL */", include_str!("console/capital.js"))
}
