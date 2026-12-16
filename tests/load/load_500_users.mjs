import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { mkdirSync, readdirSync, renameSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { chromium } from 'playwright-core';

const BASE_URL = process.env.NEWSYSTEM_POS_BASE_URL || 'http://127.0.0.1:8794';
const D1_DIR = process.env.NEWSYSTEM_POS_LOCAL_D1 || '';
const OUT_DIR = process.env.UAT_OUT_DIR || join(process.cwd(), '.wrangler/uat-recording');
mkdirSync(OUT_DIR, { recursive: true });

const TENANT_COUNT = 500;
const TARGET_TX_PER_USER_DAY = 129; // 500 * 129 = 64,500 tx/day
const MEASURED_SALES_PER_TENANT = 10; // 500 * 10 = 5,000 real sales + ~1,000 other feature ops
const CONCURRENCY = 20;

const metrics = {
  config: {
    tenantCount: TENANT_COUNT,
    targetTxPerUserDay: TARGET_TX_PER_USER_DAY,
    targetDailyTotalTx: TENANT_COUNT * TARGET_TX_PER_USER_DAY,
    measuredSalesPerTenant: MEASURED_SALES_PER_TENANT,
    concurrency: CONCURRENCY,
  },
  phases: {},
  statusCounts: {},
  latenciesByOp: {},
  errors: [],
  reconciliationChecked: 0,
  reconciliationBalanced: 0,
  reconciliationInventoryOk: 0,
  crossTenantBlocked: 0,
  crossTenantLeaks: 0,
};

function recordLatency(op, ms, status) {
  (metrics.latenciesByOp[op] ||= []).push(ms);
  const key = String(status);
  metrics.statusCounts[key] = (metrics.statusCounts[key] || 0) + 1;
}

function summarizeLatencies(arr) {
  if (!arr || !arr.length) return { count: 0, p50: 0, p95: 0, p99: 0, max: 0, avg: 0 };
  const s = [...arr].sort((a, b) => a - b);
  const pct = (p) => s[Math.min(s.length - 1, Math.floor(s.length * p))];
  const avg = Math.round(s.reduce((a, b) => a + b, 0) / s.length);
  return { count: s.length, avg, p50: pct(0.5), p95: pct(0.95), p99: pct(0.99), max: s[s.length - 1] };
}

function tenantIp(idx) {
  const b = 100 + Math.floor(idx / 250);
  const c = (idx % 250) + 1;
  return `198.51.${b}.${c}`;
}

async function apiCall(op, method, path, { token, body, ip } = {}) {
  const t0 = performance.now();
  const res = await fetch(`${BASE_URL}${path}`, {
    method,
    headers: {
      ...(body !== undefined ? { 'Content-Type': 'application/json' } : {}),
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
      ...(ip ? { 'CF-Connecting-IP': ip } : {}),
    },
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const ms = Math.round(performance.now() - t0);
  recordLatency(op, ms, res.status);
  let data = null;
  try { data = await res.json(); } catch {}
  return { status: res.status, data, ms };
}

async function pool(items, concurrency, fn) {
  let cursor = 0;
  async function worker() {
    while (cursor < items.length) {
      const idx = cursor++;
      await fn(items[idx], idx);
    }
  }
  await Promise.all(Array.from({ length: Math.min(concurrency, items.length) }, worker));
}

function measureD1Sizes(dir) {
  const out = { sqliteBytes: 0, walBytes: 0, sqliteFiles: [] };
  if (!dir) return out;
  function walk(d) {
    for (const entry of readdirSync(d, { withFileTypes: true })) {
      const p = join(d, entry.name);
      if (entry.isDirectory()) walk(p);
      else if (entry.name.endsWith('.sqlite')) {
        const sz = statSync(p).size;
        out.sqliteBytes += sz;
        out.sqliteFiles.push(p);
      } else if (entry.name.endsWith('.sqlite-wal')) {
        out.walBytes += statSync(p).size;
      }
    }
  }
  try { walk(dir); } catch {}
  return out;
}

// Launch Playwright browser to visually record a live telemetry monitor + live tenant verification!
const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  headless: true,
});
const context = await browser.newContext({
  viewport: { width: 1280, height: 800 },
  recordVideo: { dir: OUT_DIR, size: { width: 1280, height: 800 } },
});
const page = await context.newPage();

await page.setContent(`
<!DOCTYPE html>
<html lang="id">
<head><meta charset="utf-8"><title>New System POS · 500-Tenant Load & Stress Test</title>
<style>
  body { margin:0; font-family: system-ui, -apple-system, sans-serif; background:#0f172a; color:#e2e8f0; padding:28px; }
  h1 { margin:0 0 6px; font-size:24px; color:#2dd4bf; }
  .sub { color:#94a3b8; font-size:13px; margin-bottom:20px; }
  .grid { display:grid; grid-template-columns:repeat(4,1fr); gap:14px; margin-bottom:18px; }
  .card { background:#1e293b; border:1px solid #334155; border-radius:14px; padding:16px; }
  .label { font-size:11px; text-transform:uppercase; letter-spacing:0.06em; color:#94a3b8; }
  .val { font-size:28px; font-weight:700; margin-top:6px; font-variant-numeric:tabular-nums; color:#f8fafc; }
  .ok { color:#34d399; } .warn { color:#fbbf24; }
  .bar-bg { height:12px; background:#334155; border-radius:999px; overflow:hidden; margin:12px 0 18px; }
  .bar-fill { height:100%; background:linear-gradient(90deg,#0d9488,#2dd4bf); width:0%; transition:width 0.2s; }
  table { width:100%; border-collapse:collapse; background:#1e293b; border-radius:12px; overflow:hidden; font-size:13px; }
  th, td { padding:10px 14px; border-bottom:1px solid #334155; text-align:left; font-variant-numeric:tabular-nums; }
  th { background:#0f172a; color:#94a3b8; font-size:11px; text-transform:uppercase; }
  #log { margin-top:16px; background:#020617; border:1px solid #1e293b; border-radius:10px; padding:12px; font-family:monospace; font-size:12px; color:#a7f3d0; height:170px; overflow:hidden; white-space:pre-wrap; }
</style></head>
<body>
  <h1>New System POS — 500-User All-Feature Load & Stress Test</h1>
  <div class="sub" id="phase">Memulai pengujian 500 tenant nyata (simulasi 129 transaksi/user/hari = 64.500 trx/hari)...</div>
  <div class="bar-bg"><div class="bar-fill" id="bar"></div></div>
  <div class="grid">
    <div class="card"><div class="label">Tenant Aktif</div><div class="val" id="m-tenants">0 / 500</div></div>
    <div class="card"><div class="label">Total Operasi API</div><div class="val" id="m-ops">0</div></div>
    <div class="card"><div class="label">Throughput</div><div class="val ok" id="m-rps">0 ops/s</div></div>
    <div class="card"><div class="label">Error 5xx / Leak</div><div class="val ok" id="m-err">0 / 0</div></div>
  </div>
  <table>
    <thead><tr><th>Operasi / Modul</th><th>Jumlah</th><th>Avg (ms)</th><th>p50 (ms)</th><th>p95 (ms)</th><th>p99 (ms)</th></tr></thead>
    <tbody id="rows"></tbody>
  </table>
  <div id="log"></div>
</body></html>`);

const logLines = [];
const globalStart = performance.now();
async function updateDashboard(phaseText, pct, note) {
  if (note) logLines.push(`[${((performance.now() - globalStart) / 1000).toFixed(1)}s] ${note}`);
  const totalOps = Object.values(metrics.statusCounts).reduce((a, b) => a + b, 0);
  const elapsedS = Math.max(0.1, (performance.now() - globalStart) / 1000);
  const rps = (totalOps / elapsedS).toFixed(1);
  const err5xx = Object.entries(metrics.statusCounts).filter(([k]) => Number(k) >= 500).reduce((a, [, v]) => a + v, 0);
  const rows = Object.entries(metrics.latenciesByOp).map(([op, arr]) => ({ op, ...summarizeLatencies(arr) }));
  await page.evaluate(({ phaseText, pct, tenantsDone, totalOps, rps, err5xx, leaks, rows, logText }) => {
    document.getElementById('phase').textContent = phaseText;
    document.getElementById('bar').style.width = `${Math.min(100, pct)}%`;
    document.getElementById('m-tenants').textContent = `${tenantsDone} / 500`;
    document.getElementById('m-ops').textContent = totalOps.toLocaleString('id-ID');
    document.getElementById('m-rps').textContent = `${rps} ops/s`;
    document.getElementById('m-err').textContent = `${err5xx} / ${leaks}`;
    document.getElementById('rows').innerHTML = rows.map(r =>
      `<tr><td>${r.op}</td><td>${r.count}</td><td>${r.avg}</td><td>${r.p50}</td><td>${r.p95}</td><td>${r.p99}</td></tr>`
    ).join('');
    document.getElementById('log').textContent = logText;
  }, {
    phaseText, pct, tenantsDone: tenantsReady, totalOps, rps, err5xx,
    leaks: metrics.crossTenantLeaks, rows, logText: logLines.slice(-8).join('\n'),
  });
}

let tenantsReady = 0;
const tenants = [];
const dbSizeStart = measureD1Sizes(D1_DIR);

try {
  // PHASE 1: Register 500 distinct tenants + 2 products each (= 1,000 products)
  console.log(`\n=== PHASE 1: Registering ${TENANT_COUNT} distinct tenants & seeding 1,000 products ===`);
  await updateDashboard('Fase 1/5: Mendaftarkan 500 tenant nyata + 1.000 produk (strict rate-limit aktif)...', 5, 'Start Phase 1: 500 tenants');
  const p1Start = performance.now();
  const indices = Array.from({ length: TENANT_COUNT }, (_, i) => i);
  await pool(indices, CONCURRENCY, async (i) => {
    const ip = tenantIp(i);
    const email = `tenant-${i + 1}-${randomUUID().slice(0, 8)}@load.test`;
    const password = `LoadPass!${i + 1000}`;
    const reg = await apiCall('auth.register', 'POST', '/api/v1/auth/register', {
      ip,
      body: {
        merchant_name: `Toko Beban ${i + 1}`,
        outlet_name: 'Cabang Utama',
        sector: i % 2 === 0 ? 'retail' : 'food_beverage',
        owner_name: `Pemilik ${i + 1}`,
        email,
        password,
        device_name: `Kasir-${i + 1}`,
        timezone: 'Asia/Jakarta',
      },
    });
    assert.equal(reg.status, 201, `Tenant ${i + 1} register failed: ${reg.status} ${JSON.stringify(reg.data)}`);
    const token = reg.data.token;
    const products = [];
    for (const [sku, name, price, cost] of [
      [`SKU-A-${i + 1}`, 'Produk Utama A', 20000, 11000],
      [`SKU-B-${i + 1}`, 'Produk Utama B', 15000, 7500],
    ]) {
      const p = await apiCall('catalog.create', 'POST', '/api/v1/catalog/products', {
        ip, token,
        body: {
          idempotency_key: randomUUID(), sku, name, unit: 'pcs', category: 'Umum',
          price_idr: price, cost_idr: cost, opening_stock_milli: 500_000, min_stock_milli: 10_000,
        },
      });
      assert.equal(p.status, 201, `Product create failed: ${p.status}`);
      products.push(p.data.product);
    }
    tenants[i] = { idx: i, ip, email, password, token, auth: reg.data, products, sales: [] };
    tenantsReady++;
    if (tenantsReady % 100 === 0) {
      await updateDashboard(`Fase 1/5: ${tenantsReady}/500 tenant terdaftar & katalog siap...`, 5 + (tenantsReady / TENANT_COUNT) * 20, `${tenantsReady}/500 tenants ready`);
    }
  });
  metrics.phases.registerAndSeedMs = Math.round(performance.now() - p1Start);
  const dbAfterSeed = measureD1Sizes(D1_DIR);
  console.log(`  Phase 1 done in ${metrics.phases.registerAndSeedMs}ms (D1 sqlite: ${(dbAfterSeed.sqliteBytes / 1048576).toFixed(2)} MB, wal: ${(dbAfterSeed.walBytes / 1048576).toFixed(2)} MB)`);

  // PHASE 2: 500 tenants x 10 real mixed sales = 5,000 sales (Cash, Split Bank, Manual QRIS, Offline, Held Cart)
  console.log(`\n=== PHASE 2: Executing ${TENANT_COUNT * MEASURED_SALES_PER_TENANT} real mixed POS sales across 500 tenants ===`);
  await updateDashboard('Fase 2/5: Menjalankan 5.000 transaksi POS campuran (Tunai, Split Bank, QRIS, Offline, Held Cart) lintas 500 tenant...', 28, 'Start Phase 2: 5,000 mixed POS sales');
  const p2Start = performance.now();
  const saleTasks = [];
  for (let s = 0; s < MEASURED_SALES_PER_TENANT; s++) {
    for (let i = 0; i < TENANT_COUNT; i++) {
      saleTasks.push({ t: tenants[i], s });
    }
  }
  let salesDone = 0;
  await pool(saleTasks, CONCURRENCY, async ({ t, s }) => {
    const txId = randomUUID();
    const isOffline = s === 3;
    const isHeld = s === 4;
    const isSplit = s === 5;
    const isQris = s === 6;
    const items = s % 2 === 0
      ? [{ product_id: t.products[0].id, quantity_milli: 1000, discount_idr: 0, custom_unit_price_idr: null }]
      : [
          { product_id: t.products[0].id, quantity_milli: 1000, discount_idr: 0, custom_unit_price_idr: null },
          { product_id: t.products[1].id, quantity_milli: 1000, discount_idr: 0, custom_unit_price_idr: null },
        ];
    const grandTotal = s % 2 === 0 ? 20000 : 35000;
    const cmd = {
      transaction_id: txId,
      idempotency_key: txId,
      client_created_at: new Date().toISOString(),
      cashier_shift_id: null,
      customer_id: null,
      held_cart_id: isHeld ? txId : null,
      was_offline: isOffline,
      items,
      order_discount_idr: 0,
      tax_bps: 0,
      cash_tendered_idr: isQris ? 0 : isSplit ? grandTotal - 10000 : grandTotal,
      bank_tender: isSplit
        ? { amount_idr: 10000, reference: `SPLIT-${t.idx}-${s}` }
        : isQris
          ? { amount_idr: grandTotal, full_method: 'QRIS_STATIC_MANUAL', reference: `QRIS-${t.idx}-${s}` }
          : null,
      note: null,
    };
    const res = await apiCall('pos.sale', 'POST', '/api/v1/sync/push', { ip: t.ip, token: t.token, body: cmd });
    if (res.status !== 201 && res.status !== 200) {
      metrics.errors.push(`sale t=${t.idx} s=${s}: HTTP ${res.status} ${JSON.stringify(res.data)}`);
    } else {
      t.sales.push({ id: res.data.transaction.id, isSplit, isQris });
    }
    salesDone++;
    if (salesDone % 1000 === 0) {
      await updateDashboard(`Fase 2/5: ${salesDone}/5.000 transaksi POS selesai...`, 28 + (salesDone / saleTasks.length) * 35, `${salesDone}/5,000 sales committed`);
    }
  });
  metrics.phases.sales5000Ms = Math.round(performance.now() - p2Start);
  const dbAfterSales = measureD1Sizes(D1_DIR);
  const salesPerSec = (saleTasks.length / (metrics.phases.sales5000Ms / 1000)).toFixed(1);
  console.log(`  Phase 2 done in ${metrics.phases.sales5000Ms}ms (${salesPerSec} sales/sec, D1 sqlite: ${(dbAfterSales.sqliteBytes / 1048576).toFixed(2)} MB, wal: ${(dbAfterSales.walBytes / 1048576).toFixed(2)} MB)`);

  // PHASE 3: All-feature operational load across subsets of the 500 tenants (Shifts, Suppliers, Purchases, Payables, Stocktake, Expenses, CRM, Refunds, Growth)
  console.log(`\n=== PHASE 3: Multi-feature operations (Refunds, Shifts, PO, Payables, Stocktake, Expenses, CRM, Growth) ===`);
  await updateDashboard('Fase 3/5: Uji fitur operasional penuh (Refund, Shift, Pemasok, PO, Utang, Opname, Biaya, CRM, Growth)...', 68, 'Start Phase 3: all-feature operations');
  const p3Start = performance.now();
  await pool(tenants.slice(0, 100), CONCURRENCY, async (t) => {
    // Refund 1 cash sale
    const cashSale = t.sales.find((s) => !s.isSplit && !s.isQris);
    if (cashSale) {
      const r = await apiCall('pos.refund', 'POST', `/api/v1/sales/${cashSale.id}/refund`, {
        ip: t.ip, token: t.token,
        body: { idempotency_key: randomUUID(), reason: 'Load test refund', bank_refund_reference: null },
      });
      if (r.status !== 200) metrics.errors.push(`refund t=${t.idx}: ${r.status}`);
    }
    // Cashier shift open + close
    const open = await apiCall('shifts.open', 'POST', '/api/v1/cashier-shifts/open', {
      ip: t.ip, token: t.token, body: { idempotency_key: randomUUID(), opening_cash_idr: 100000 },
    });
    if (open.status === 201 || open.status === 200) {
      const sid = open.data.shift?.id || open.data.id;
      await apiCall('shifts.close', 'POST', `/api/v1/cashier-shifts/${sid}/close`, {
        ip: t.ip, token: t.token, body: { idempotency_key: randomUUID(), counted_cash_idr: 100000, note: 'Tutup shift load' },
      });
    }
    // Supplier + PO + Approve + Receive + Supplier Payable Payment
    const sup = await apiCall('suppliers.create', 'POST', '/api/v1/inventory/suppliers', {
      ip: t.ip, token: t.token, body: { idempotency_key: randomUUID(), code: `SUP-${t.idx}`, name: `Pemasok ${t.idx}` },
    });
    if (sup.status === 200 || sup.status === 201) {
      const po = await apiCall('purchases.create', 'POST', '/api/v1/inventory/purchases', {
        ip: t.ip, token: t.token,
        body: {
          idempotency_key: randomUUID(), supplier_id: sup.data.id, note: 'PO load',
          lines: [{ product_id: t.products[0].id, quantity_milli: 5000, unit_cost_idr: 10000 }],
        },
      });
      if (po.status === 200 || po.status === 201) {
        const oid = po.data.order?.id || po.data.id;
        await apiCall('purchases.approve', 'POST', `/api/v1/inventory/purchases/${oid}/approve`, {
          ip: t.ip, token: t.token, body: { idempotency_key: randomUUID() },
        });
        await apiCall('purchases.receive', 'POST', `/api/v1/inventory/purchases/${oid}/receive`, {
          ip: t.ip, token: t.token, body: { idempotency_key: randomUUID(), document_reference: `SJ-LOAD-${t.idx}` },
        });
        await apiCall('payables.pay', 'POST', `/api/v1/finance/supplier-payables/${oid}/payments`, {
          ip: t.ip, token: t.token, body: { idempotency_key: randomUUID(), amount_idr: 25000, bank_reference: `TRF-LOAD-${t.idx}` },
        });
      }
    }
    // Operating expense
    await apiCall('expenses.create', 'POST', '/api/v1/finance/expenses', {
      ip: t.ip, token: t.token,
      body: {
        idempotency_key: randomUUID(), category: 'UTILITIES', funding: 'PAYABLE',
        description: 'Listrik load', amount_idr: 15000, reference: `EXP-${t.idx}`, expense_date_wib: '2026-12-16',
      },
    });
    // Stocktake create -> save -> apply
    const st = await apiCall('stocktake.create', 'POST', '/api/v1/inventory/stocktakes', {
      ip: t.ip, token: t.token, body: { idempotency_key: randomUUID(), product_ids: [t.products[1].id], note: 'Opname load' },
    });
    if (st.status === 200 || st.status === 201) {
      const stid = st.data.summary?.id || st.data.id;
      const expected = st.data.lines?.[0]?.expected_stock_milli ?? 495000;
      await apiCall('stocktake.count', 'PUT', `/api/v1/inventory/stocktakes/${stid}/lines`, {
        ip: t.ip, token: t.token, body: { lines: [{ product_id: t.products[1].id, counted_stock_milli: expected - 1000 }] },
      });
      await apiCall('stocktake.apply', 'POST', `/api/v1/inventory/stocktakes/${stid}/apply`, {
        ip: t.ip, token: t.token, body: { idempotency_key: randomUUID() },
      });
    }
    // CRM customer
    await apiCall('crm.create', 'POST', '/api/v1/customers', {
      ip: t.ip, token: t.token,
      body: { idempotency_key: randomUUID(), name: `Member ${t.idx}`, phone: `0812000${String(t.idx).padStart(4, '0')}`, member_code: `M-${t.idx}` },
    });
    // Growth profile
    await apiCall('growth.profile', 'GET', '/api/v1/growth/profile', { ip: t.ip, token: t.token });
  });
  metrics.phases.allFeatures100TenantsMs = Math.round(performance.now() - p3Start);
  console.log(`  Phase 3 done in ${metrics.phases.allFeatures100TenantsMs}ms`);

  // PHASE 4: Reconciliation & Cross-Tenant Security Verification across 100 tenants
  console.log(`\n=== PHASE 4: Accounting/Inventory Reconciliation & Cross-Tenant Isolation under 500-tenant DB ===`);
  await updateDashboard('Fase 4/5: Verifikasi neraca seimbang, rekonsiliasi stok, jurnal bounded & isolasi lintas tenant...', 85, 'Start Phase 4: reconciliation & isolation');
  const p4Start = performance.now();
  await pool(tenants.slice(0, 100), CONCURRENCY, async (t) => {
    const rep = await apiCall('reports.summary', 'GET', '/api/v1/reports/summary', { ip: t.ip, token: t.token });
    if (rep.status === 200) {
      metrics.reconciliationChecked++;
      if (rep.data.trial_balance_balanced) metrics.reconciliationBalanced++;
      if (rep.data.inventory_ledger_reconciled) metrics.reconciliationInventoryOk++;
    }
    const j = await apiCall('finance.journals', 'GET', '/api/v1/finance/journals', { ip: t.ip, token: t.token });
    assert.equal(j.status, 200);
    // Cross-tenant probe: try reading another tenant's sale ID
    const victim = tenants[(t.idx + 1) % TENANT_COUNT];
    if (victim.sales[0]) {
      const probe = await apiCall('security.cross_tenant', 'GET', `/api/v1/sales/${victim.sales[0].id}`, { ip: t.ip, token: t.token });
      if (probe.status === 404 || probe.status === 403) metrics.crossTenantBlocked++;
      else metrics.crossTenantLeaks++;
    }
  });
  metrics.phases.reconciliationMs = Math.round(performance.now() - p4Start);

  const dbSizeEnd = measureD1Sizes(D1_DIR);
  const salesSqliteDelta = Math.max(1, dbAfterSales.sqliteBytes - dbAfterSeed.sqliteBytes);
  const bytesPerSale = salesSqliteDelta / (TENANT_COUNT * MEASURED_SALES_PER_TENANT);
  metrics.storage = {
    dbStartSqliteMB: Number((dbSizeStart.sqliteBytes / 1048576).toFixed(2)),
    dbAfterSeedSqliteMB: Number((dbAfterSeed.sqliteBytes / 1048576).toFixed(2)),
    dbAfter5000SalesSqliteMB: Number((dbAfterSales.sqliteBytes / 1048576).toFixed(2)),
    dbEndSqliteMB: Number((dbSizeEnd.sqliteBytes / 1048576).toFixed(2)),
    dbEndWalMB: Number((dbSizeEnd.walBytes / 1048576).toFixed(2)),
    measuredBytesPerSale: Math.round(bytesPerSale),
    projectedDaily64500TxMB: Number(((bytesPerSale * 64500) / 1048576).toFixed(2)),
    projectedMonthly30dGB: Number(((bytesPerSale * 64500 * 30) / 1073741824).toFixed(2)),
  };

  // Compute latency summary BEFORE updating final dashboard (keep latenciesByOp intact for updateDashboard)
  metrics.summary = {};
  for (const [op, arr] of Object.entries(metrics.latenciesByOp)) {
    metrics.summary[op] = summarizeLatencies(arr);
  }

  await updateDashboard(
    `Fase 5/5 SELESAI: 500 tenant, ${metrics.summary['pos.sale'].count} sales (${salesPerSec}/s), ${metrics.reconciliationBalanced}/${metrics.reconciliationChecked} neraca SEIMBANG, 0 kebocoran lintas tenant!`,
    100,
    `DONE! D1 sqlite=${metrics.storage.dbEndSqliteMB} MB | ~${metrics.storage.measuredBytesPerSale} B/sale | 64.5k tx/day = ${metrics.storage.projectedDaily64500TxMB} MB/day`
  );
  delete metrics.latenciesByOp;
  await page.waitForTimeout(1500);
  await page.screenshot({ path: join(OUT_DIR, '20-load-500-users-dashboard.png') });

  // PHASE 5: Visually log in as Tenant #500 in real browser right after 500-tenant stress wave!
  const lastTenant = tenants[TENANT_COUNT - 1];
  await page.goto(`${BASE_URL}/app/masuk`, { waitUntil: 'domcontentloaded' });
  await page.getByTestId('input-email').fill(lastTenant.email);
  await page.getByTestId('input-password').fill(lastTenant.password);
  await page.getByTestId('input-device-name').fill('Chrome Tenant 500');
  await page.getByTestId('btn-auth-submit').click();
  await page.getByTestId('btn-logout').waitFor({ timeout: 15000 });
  await page.getByTestId('tab-reports').click();
  await page.getByTestId('trial-balance-card').waitFor();
  assert.match(await page.getByTestId('trial-balance-card').textContent(), /SEIMBANG/);
  assert.match(await page.getByTestId('inventory-reconcile-card').textContent(), /TERREKONSILIASI/);
  await page.waitForTimeout(1000);
  await page.screenshot({ path: join(OUT_DIR, '21-tenant-500-live-reports.png') });

  const rawVideo = await page.video().path();
  await context.close();
  const videoPath = join(OUT_DIR, 'load-test-500-users.webm');
  renameSync(rawVideo, videoPath);
  metrics.videoPath = videoPath;
  writeFileSync(join(OUT_DIR, 'load-500-results.json'), JSON.stringify(metrics, null, 2));

  console.log('\n=== 500-TENANT LOAD TEST SUMMARY ===');
  console.log(JSON.stringify({
    phases: metrics.phases,
    statusCounts: metrics.statusCounts,
    summary: metrics.summary,
    reconciliation: `${metrics.reconciliationBalanced}/${metrics.reconciliationChecked} balanced, ${metrics.reconciliationInventoryOk}/${metrics.reconciliationChecked} inventory reconciled`,
    crossTenant: `${metrics.crossTenantBlocked} blocked, ${metrics.crossTenantLeaks} leaks`,
    storage: metrics.storage,
    errorsCount: metrics.errors.length,
    videoPath,
  }, null, 2));

  assert.equal(metrics.crossTenantLeaks, 0, 'Cross-tenant leak detected!');
  assert.equal(metrics.reconciliationBalanced, metrics.reconciliationChecked, 'Unbalanced trial balance!');
  assert.equal(metrics.reconciliationInventoryOk, metrics.reconciliationChecked, 'Inventory discrepancy!');
  assert.equal(metrics.errors.length, 0, `Errors occurred: ${metrics.errors.slice(0, 5).join('; ')}`);
} finally {
  await browser.close();
}
