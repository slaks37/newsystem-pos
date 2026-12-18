import { attachProductPhoto } from '../support/product-photo.mjs';
import assert from 'node:assert/strict';
import { mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { chromium } from 'playwright-core';

const BASE_URL = process.env.NEWSYSTEM_POS_BASE_URL || 'http://127.0.0.1:8795';
const OUT_DIR = process.env.UAT_OUT_DIR || join(process.cwd(), '.wrangler/uat-recording');
mkdirSync(OUT_DIR, { recursive: true });

const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
const results = [];
const pageErrors = [];
const consoleErrors = [];

async function banner(page, stepNo, title) {
  await page.evaluate(({ stepNo, title }) => {
    let el = document.getElementById('uat-overlay-banner');
    if (!el) {
      el = document.createElement('div');
      el.id = 'uat-overlay-banner';
      Object.assign(el.style, {
        position: 'fixed',
        bottom: '14px',
        right: '14px',
        zIndex: '999999',
        background: 'rgba(15, 23, 42, 0.92)',
        color: '#f8fafc',
        padding: '10px 16px',
        borderRadius: '12px',
        fontFamily: 'system-ui, -apple-system, sans-serif',
        fontSize: '13px',
        fontWeight: '600',
        boxShadow: '0 8px 24px rgba(0,0,0,0.28)',
        border: '1px solid rgba(45,212,191,0.55)',
        pointerEvents: 'none',
      });
      document.body.appendChild(el);
    }
    el.textContent = `UAT ${stepNo}/19 · ${title}`;
  }, { stepNo, title });
}

async function runStep(page, stepNo, name, fn, shotName) {
  const started = Date.now();
  await banner(page, stepNo, name);
  await fn();
  await page.waitForTimeout(350);
  if (shotName) {
    await page.screenshot({ path: join(OUT_DIR, shotName), fullPage: false });
  }
  const ms = Date.now() - started;
  results.push({ step: stepNo, feature: name, status: 'PASS', ms });
  console.log(`  [PASS] ${String(stepNo).padStart(2, '0')}/19 ${name} (${ms}ms)`);
}

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  headless: true,
});

const context = await browser.newContext({
  viewport: { width: 1280, height: 800 },
  recordVideo: { dir: OUT_DIR, size: { width: 1280, height: 800 } },
});

const page = await context.newPage();
page.on('pageerror', (err) => pageErrors.push(err.message));
page.on('console', (msg) => {
  if (msg.type() === 'error') {
    const text = msg.text();
    // Ignore expected offline network fetch logs while offline mode is explicitly tested
    if (!text.includes('ERR_INTERNET_DISCONNECTED') && !text.includes('Failed to load resource')) {
      consoleErrors.push(text);
    }
  }
});

let apiToken = '';
let registeredEmail = `uat-owner-${Date.now()}@newsystem.test`;
const oldPassword = 'UatPassword123!';
const newPassword = 'UatNewPassword456!';
let resetCode = '';

page.on('response', async (resp) => {
  try {
    if (resp.url().endsWith('/api/v1/auth/register') && resp.status() === 201) {
      const json = await resp.json();
      apiToken = json.token;
    } else if (resp.url().endsWith('/api/v1/auth/login') && resp.status() === 200) {
      const json = await resp.json();
      apiToken = json.token;
    } else if (resp.url().endsWith('/api/v1/auth/forgot-password') && resp.status() === 200) {
      const json = await resp.json();
      if (json.dev_preview_code) resetCode = json.dev_preview_code;
    }
  } catch {}
});

async function apiGet(path) {
  const res = await fetch(`${BASE_URL}${path}`, {
    headers: { Authorization: `Bearer ${apiToken}` },
  });
  assert.equal(res.status, 200, `GET ${path} -> ${res.status}`);
  return res.json();
}

let videoPath = '';
try {
  console.log(`\n=== New System POS Full All-Feature Playwright UAT (${BASE_URL}) ===\n`);

  // 1. Public Homepage
  await runStep(page, 1, 'Beranda Publik SSR (/)', async () => {
    await page.goto(`${BASE_URL}/`, { waitUntil: 'domcontentloaded' });
    await page.locator('h1').first().waitFor();
  }, '01-public-home.png');

  // 2. Register Merchant
  await runStep(page, 2, 'Daftar Bisnis Baru (Register)', async () => {
    await page.goto(`${BASE_URL}/app`, { waitUntil: 'domcontentloaded' });
    await page.getByTestId('input-merchant-name').fill('Warung Nusantara UAT');
    await page.getByTestId('input-outlet-name').fill('Outlet Pusat');
    await page.getByTestId('select-sector').selectOption('food_beverage');
    await page.getByTestId('input-owner-name').fill('Siti Pemilik');
    await page.getByTestId('input-email').fill(registeredEmail);
    await page.getByTestId('input-password').fill(oldPassword);
    await page.getByTestId('input-device-name').fill('Kasir UAT Utama');
    await page.getByTestId('btn-auth-submit').click();
    await page.getByTestId('btn-logout').waitFor({ timeout: 15000 });
    await page.getByTestId('owner-home').waitFor();
  }, '02-owner-home.png');

  // 3. Logout -> Forgot Password -> 6-digit Reset -> Login with New Password
  await runStep(page, 3, 'Lupa Kata Sandi & Reset Kode 6 Digit + Login Ulang', async () => {
    await page.getByTestId('btn-logout').click();
    await page.getByTestId('auth-tab-login').click();
    await page.getByTestId('btn-forgot-password').click();
    await page.getByTestId('input-forgot-email').fill(registeredEmail);
    await page.getByTestId('btn-send-reset-code').click();
    await page.getByTestId('input-reset-code').waitFor();
    assert.match(resetCode, /^\d{6}$/, 'Expected 6-digit reset code');
    await page.getByTestId('input-reset-code').fill(resetCode);
    await page.getByTestId('input-new-password').fill(newPassword);
    await page.getByTestId('btn-confirm-reset').click();
    await page.getByTestId('auth-info').filter({ hasText: /Kata sandi berhasil diperbarui/ }).waitFor();
    await page.getByTestId('input-password').fill(newPassword);
    await page.getByTestId('btn-auth-submit').click();
    await page.getByTestId('btn-logout').waitFor({ timeout: 15000 });
  }, '03-after-password-reset.png');

  // 4. Catalog & Stock (Physical product + Service product + CSV bulk import + Manual stock +5)
  await runStep(page, 4, 'Produk & Stok (Barang, Jasa, CSV Impor, Mutasi Stok)', async () => {
    await page.getByTestId('tab-catalog').click();
    await page.getByTestId('input-prod-name').fill('Kopi Susu Gula Aren');
    await page.getByTestId('input-prod-sku').fill('KOPI-UAT');
    await page.getByTestId('input-prod-price').fill('25000');
    await page.getByTestId('input-prod-cost').fill('10000');
    await page.getByTestId('input-prod-stock').fill('20');
    await attachProductPhoto(page);
    await page.getByTestId('btn-create-product').click();
    await page.getByText('KOPI-UAT', { exact: true }).waitFor();

    // Service product (no stock)
    await page.getByTestId('product-kind').selectOption('service');
    await page.getByTestId('input-prod-name').fill('Jasa Antar Lokal');
    await page.getByTestId('input-prod-sku').fill('JASA-UAT');
    await page.getByTestId('input-prod-price').fill('15000');
    await attachProductPhoto(page);
    await page.getByTestId('btn-create-product').click();
    await page.getByText('JASA-UAT', { exact: true }).waitFor();
    await page.getByTestId('product-kind').selectOption('goods');

    // CSV bulk import
    await page.getByText('Impor katalog, menu, atau layanan', { exact: true }).click();
    await page.getByLabel('Berkas CSV').setInputFiles({
      name: 'katalog-uat.csv',
      mimeType: 'text/csv',
      buffer: Buffer.from('\uFEFFsku;nama;harga;kategori;merek;kode_barang;barcode;satuan;hpp\nROTI-UAT;Roti Bakar Coklat;18000;Roti;Dapur;RB-01;899001;pcs;8000'),
    });
    await page.getByText('CSV siap diperiksa.').waitFor();
    await page.getByRole('button', { name: 'Pratinjau katalog' }).click();
    await page.getByText('1 baris siap disimpan.').waitFor();
    await page.getByRole('button', { name: 'Simpan katalog' }).click();
    await page.getByText('1 baris tersimpan.', { exact: true }).waitFor();

    // Manual + Stok on ROTI-UAT
    const rotiRow = page.locator('tr', { hasText: 'ROTI-UAT' });
    page.once('dialog', (d) => d.accept('10'));
    await rotiRow.getByRole('button', { name: '+ Stok' }).click();
    await rotiRow.getByText('10 pcs').waitFor();
  }, '04-catalog-stock.png');

  // 5. Cashier Shift Open & Cash Movements
  await runStep(page, 5, 'Shift Kasir (Buka Shift, Setor & Tarik Laci)', async () => {
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-shifts').click();
    await page.getByTestId('shift-opening-cash').fill('200000');
    await page.getByTestId('shift-open').click();
    await page.locator('[data-testid="shift-expected"]:text-is("Rp200.000")').waitFor();
    await page.getByLabel('Nominal (Rp)', { exact: true }).fill('50000');
    await page.getByLabel('Alasan', { exact: true }).fill('Tambah uang kembalian');
    await page.getByTestId('drawer-submit').click();
    await page.locator('[data-testid="shift-expected"]:text-is("Rp250.000")').waitFor();
    await page.getByTestId('drawer-operation').selectOption('withdraw');
    await page.getByLabel('Nominal (Rp)', { exact: true }).fill('20000');
    await page.getByLabel('Alasan', { exact: true }).fill('Simpan brankas');
    await page.getByTestId('drawer-submit').click();
    await page.locator('[data-testid="shift-expected"]:text-is("Rp230.000")').waitFor();
  }, '05-cashier-shift.png');

  // 6. Suppliers
  await runStep(page, 6, 'Pemasok (Tambah, Sunting, Arsip & Aktifkan Kembali)', async () => {
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-suppliers').click();
    await page.getByLabel('Kode pemasok', { exact: true }).fill('SUP-KOPI');
    await page.getByLabel('Nama pemasok', { exact: true }).fill('PT Roastery Nusantara');
    await page.getByLabel('Nama kontak', { exact: true }).fill('Andi Roaster');
    await page.getByLabel('Telepon kontak').fill('+62 812 9000 1111');
    await page.getByTestId('supplier-save').click();
    await page.getByRole('heading', { name: 'Detail pemasok' }).waitFor();
    await page.getByTestId('supplier-toggle').click();
    await page.getByRole('button', { name: 'Aktifkan kembali' }).waitFor();
    await page.getByTestId('supplier-toggle').click();
    await page.getByRole('button', { name: 'Arsipkan pemasok' }).waitFor();
  }, '06-suppliers.png');

  // 7. Purchases (PO Draft -> Approve -> Receive Stock)
  await runStep(page, 7, 'Pembelian / PO (Draf -> Setujui -> Terima Barang)', async () => {
    const cat = await apiGet('/api/v1/catalog/products');
    const kopi = cat.products.find((p) => p.sku === 'KOPI-UAT');
    const sups = await apiGet('/api/v1/inventory/suppliers');
    const sup = sups.suppliers[0];
    assert.ok(UUID_RE.test(kopi.id) && UUID_RE.test(sup.id), 'Product & Supplier IDs must be UUIDv7');

    await page.getByTestId('tab-purchases').click();
    await page.getByTestId('purchase-supplier').selectOption(sup.id);
    await page.getByLabel('Catatan pesanan').fill('Restok biji kopi UAT');
    await page.getByTestId('purchase-product').selectOption(kopi.id);
    await page.getByLabel('Kuantitas', { exact: true }).fill('10');
    await page.getByLabel('Biaya satuan (Rp)', { exact: true }).fill('9000');
    await page.getByRole('button', { name: 'Simpan draf' }).click();
    await page.getByTestId('purchase-status').filter({ hasText: /^Draf$/ }).waitFor();
    await page.getByRole('button', { name: 'Setujui pesanan' }).click();
    await page.getByTestId('purchase-status').filter({ hasText: /^Disetujui$/ }).waitFor();
    await page.getByLabel('Referensi surat jalan atau faktur').fill('SJ-UAT-001');
    await page.getByRole('button', { name: 'Terima semua barang' }).click();
    await page.getByTestId('purchase-status').filter({ hasText: /^Barang diterima$/ }).waitFor();
  }, '07-purchases.png');

  // 8. Supplier Payables (Partial Bank Payment + Audited Reversal)
  await runStep(page, 8, 'Utang Pemasok (Bayar Transfer Parsial & Jurnal Pembalik)', async () => {
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-supplier-payables').click();
    await page.getByRole('button', { name: /SJ-UAT-001/ }).click();
    const due = page.getByTestId('payable-outstanding');
    await due.filter({ hasText: /^Rp90\.000$/ }).waitFor();
    await page.getByLabel('Nominal pembayaran (Rp)', { exact: true }).fill('40000');
    await page.getByLabel('Referensi transfer yang sudah dilakukan').fill('TRF-SUP-UAT-01');
    await page.getByRole('button', { name: 'Catat pembayaran bank' }).click();
    await due.filter({ hasText: /^Rp50\.000$/ }).waitFor();
    await page.getByRole('button', { name: 'Balik pembayaran' }).click();
    await page.getByLabel('Alasan pembalik pembayaran').fill('Koreksi nominal uji UAT');
    await page.getByRole('button', { name: 'Simpan pembalik pembayaran' }).click();
    await due.filter({ hasText: /^Rp90\.000$/ }).waitFor();
  }, '08-supplier-payables.png');

  // 9. Stocktake (Atomic Inventory Count & Adjustment)
  await runStep(page, 9, 'Stok Opname (Hitung Fisik & Penyesuaian Atomik)', async () => {
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-stocktake').click();
    await page.getByLabel(/KOPI-UAT · Kopi Susu/).check();
    await page.getByLabel('Catatan opname').fill('Opname mingguan UAT');
    await page.getByTestId('stocktake-start').click();
    await page.getByLabel('Fisik KOPI-UAT').fill('28');
    await page.getByTestId('stocktake-save').click();
    await page.getByText('Hasil hitung fisik disimpan.').waitFor();
    await page.waitForFunction(() => !document.querySelector('[data-testid="stocktake-apply"]')?.disabled);
    await page.getByTestId('stocktake-apply').click();
    await page.locator('[data-testid="stocktake-status"]:text-is("Diterapkan")').waitFor();
  }, '09-stocktake.png');

  // 10. Customers & Receivables (CRM)
  await runStep(page, 10, 'Pelanggan & Piutang (Member CRM & Pelunasan Tagihan)', async () => {
    await page.getByTestId('tab-customers').click();
    await page.getByLabel('Nama pelanggan', { exact: true }).fill('Rina Pelanggan Setia');
    await page.getByLabel('Telepon', { exact: true }).fill('081288887777');
    await page.getByLabel(/Kode anggota/).fill('MEM-UAT-01');
    await page.getByRole('button', { name: 'Simpan pelanggan' }).click();
    await page.getByText('Anggota MEM-UAT-01', { exact: true }).waitFor();
    const dueDate = new Date(Date.now() + 7 * 86400_000).toISOString().slice(0, 10);
    await page.getByLabel('Referensi tagihan', { exact: true }).fill('INV-CRM-UAT');
    await page.getByLabel('Nominal tagihan (Rp)', { exact: true }).fill('75000');
    await page.getByLabel('Jatuh tempo pelanggan', { exact: true }).fill(dueDate);
    await page.getByRole('button', { name: 'Simpan tagihan' }).click();
    await page.getByText('INV-CRM-UAT', { exact: true }).waitFor();
    page.once('dialog', (d) => d.accept());
    await page.getByRole('button', { name: 'Tandai lunas' }).click();
    await page.getByText('Belum ada tagihan dalam daftar ini.').waitFor();
  }, '10-customers-crm.png');

  // 11. Cashier POS: Held Cart + PPN + Cash Checkout + Service Product + Split Payment + Manual QRIS
  await runStep(page, 11, 'Kasir (Held Cart, PPN, Tunai, Jasa, Split Bank & QRIS Manual)', async () => {
    await page.getByTestId('tab-sell').click();
    await page.getByTestId('product-card-KOPI-UAT').waitFor();

    // A) Held cart with PPN -> resume -> checkout cash
    await page.getByTestId('product-card-KOPI-UAT').click();
    await page.getByTestId('pos-apply-ppn').check();
    await page.getByLabel('Nama keranjang (opsional)', { exact: true }).fill('Meja 4 UAT');
    await page.getByTestId('btn-hold-cart').click();
    await page.getByTestId('held-cart-row').filter({ hasText: 'Meja 4 UAT' }).waitFor();
    await page.getByTestId('held-cart-row').filter({ hasText: 'Meja 4 UAT' }).getByRole('button', { name: 'Lanjutkan' }).click();
    await page.getByTestId('held-cart-active').waitFor();
    await page.getByTestId('input-cash-tendered').fill('30000');
    await page.getByTestId('btn-checkout-cash').click();
    await page.getByTestId('receipt-modal').waitFor();
    await page.waitForFunction(() => document.querySelector('[data-testid="receipt-number"]')?.textContent?.startsWith('NSP-'));
    await page.getByTestId('btn-close-receipt').click();

    // B) Service product + Goods cash sale
    await page.getByTestId('product-card-JASA-UAT').click();
    await page.getByTestId('product-card-ROTI-UAT').click();
    await page.getByTestId('input-cash-tendered').fill('40000');
    await page.getByTestId('btn-checkout-cash').click();
    await page.getByTestId('receipt-modal').waitFor();
    await page.getByTestId('btn-close-receipt').click();

    // C) Split payment (Cash + Bank Transfer)
    await page.getByTestId('product-card-KOPI-UAT').click();
    await page.getByTestId('pos-bank-enabled').check();
    await page.getByLabel('Nominal transfer (Rp)').fill('10000');
    await page.getByLabel('Referensi pembayaran masuk').fill('BANK-UAT-SPLIT-01');
    await page.getByTestId('pos-bank-confirmed').check();
    await page.getByTestId('input-cash-tendered').fill('20000');
    await page.getByTestId('btn-checkout-cash').click();
    await page.getByTestId('receipt-modal').getByText('BANK-UAT-SPLIT-01', { exact: true }).waitFor();
    await page.getByTestId('btn-close-receipt').click();

    // D) Full manual QRIS
    await page.getByTestId('product-card-ROTI-UAT').click();
    await page.getByTestId('pos-bank-enabled').check();
    await page.getByTestId('manual-method').selectOption('qris');
    await page.getByLabel('Referensi pembayaran masuk').fill('QRIS-UAT-001');
    await page.getByTestId('pos-bank-confirmed').check();
    await page.getByTestId('btn-checkout-cash').click();
    await page.getByTestId('receipt-modal').getByText('QRIS (manual)', { exact: true }).waitFor();
    await page.screenshot({ path: join(OUT_DIR, '11-pos-receipt.png') });
    await page.getByTestId('btn-close-receipt').click();
  }, '11-cashier-pos.png');

  // 12. Offline-First Sale + Reload while Offline + Auto-Sync
  await runStep(page, 12, 'Mode Offline-First (Transaksi Offline -> Reload -> Auto-Sync)', async () => {
    await page.evaluate(() => navigator.serviceWorker.ready.then(() => true));
    await page.waitForFunction(() => Boolean(navigator.serviceWorker.controller));
    await context.setOffline(true);
    await page.evaluate(() => window.dispatchEvent(new Event('offline')));
    await page.getByTestId('product-card-KOPI-UAT').click();
    await page.getByTestId('input-cash-tendered').fill('25000');
    await page.getByTestId('btn-checkout-cash').click();
    await page.getByTestId('receipt-modal').waitFor();
    assert.match(await page.getByTestId('receipt-number').textContent(), /^LOKAL-/);
    await page.getByTestId('btn-close-receipt').click();
    await page.getByTestId('outbox-pending-badge').waitFor();
    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.getByTestId('outbox-pending-badge').waitFor({ timeout: 15000 });
    await context.setOffline(false);
    await page.evaluate(() => window.dispatchEvent(new Event('online')));
    await page.getByTestId('outbox-pending-badge').waitFor({ state: 'hidden', timeout: 15000 });
  }, '12-offline-synced.png');

  // 13. Transactions & Full Split Refund
  await runStep(page, 13, 'Riwayat Transaksi & Refund Gabungan (Stok + Jurnal Balik)', async () => {
    await page.getByTestId('tab-transactions').click();
    await page.getByTestId('transactions-table').waitFor();
    const refundBtn = page.getByRole('button', { name: 'Catat refund gabungan', exact: true });
    await refundBtn.waitFor();
    page.on('dialog', async (dialog) => {
      if (dialog.message().startsWith('Refund seluruh')) return dialog.accept('Pembeli batal (UAT)');
      await dialog.accept('REFUND-BANK-UAT-01');
    });
    await refundBtn.click();
    await page.getByText('REFUNDED', { exact: true }).first().waitFor();
  }, '13-transactions-refund.png');

  // 14. Operating Expenses + Reversal
  await runStep(page, 14, 'Biaya Operasional (Catat Beban & Jurnal Pembalik)', async () => {
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-expenses').click();
    await page.getByLabel('Deskripsi', { exact: true }).fill('Listrik Outlet Bulan Ini');
    await page.getByLabel('Nominal (Rp)', { exact: true }).fill('50000');
    await page.getByTestId('expense-category').selectOption('UTILITIES');
    await page.getByTestId('expense-funding').selectOption('PAYABLE');
    await page.getByLabel('Referensi bukti', { exact: true }).fill('PLN-UAT-01');
    await page.getByRole('button', { name: 'Simpan biaya' }).click();
    const item = page.getByRole('listitem').filter({ hasText: 'Listrik Outlet Bulan Ini' });
    await item.waitFor();
    await item.getByRole('button', { name: 'Balik biaya' }).click();
    await page.getByLabel('Alasan pembalik').fill('Salah input periode');
    await page.getByRole('button', { name: 'Simpan jurnal pembalik' }).click();
    await item.getByText('Dibalik · Salah input periode').waitFor();
  }, '14-expenses.png');

  // 15. Owner Finance & Double-Entry Reconciliation
  await runStep(page, 15, 'Keuangan & Rekonsiliasi (Neraca Seimbang & Buku Stok)', async () => {
    await page.getByTestId('tab-reports').click();
    await page.getByTestId('trial-balance-card').waitFor();
    assert.match(await page.getByTestId('trial-balance-card').textContent(), /SEIMBANG/);
    assert.match(await page.getByTestId('inventory-reconcile-card').textContent(), /TERREKONSILIASI/);
  }, '15-finance-reports.png');

  // 16. Growth (Level Up / Naik Kelas)
  await runStep(page, 16, 'Level Up / Growth (Skor, Progresi & Target Omzet)', async () => {
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-growth').click();
    await page.getByTestId('growth-first-sale').waitFor();
    const due = new Date(Date.now() + 30 * 86400_000).toISOString().slice(0, 10);
    await page.getByLabel('Nama target', { exact: true }).fill('Target UAT 1 Juta');
    await page.getByLabel('Omzet bersih tunai (Rp)').fill('1000000');
    await page.getByLabel('Batas waktu (WIB)').fill(due);
    await page.getByRole('button', { name: 'Simpan target', exact: true }).click();
    await page.getByTestId('growth-target').getByText('Target UAT 1 Juta').waitFor();
  }, '16-growth.png');

  // 17. Partnership
  await runStep(page, 17, 'Kemitraan (Portal Kesiapan & Pengajuan Usaha)', async () => {
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-partnership').click();
    await page.getByRole('heading', { name: /Pengajuan/i }).first().waitFor();
  }, '17-partnership.png');

  // 18. Devices & Team (Add Outlet + Pair Cashier Staff)
  await runStep(page, 18, 'Perangkat & Tim (Tambah Outlet Baru & Pasangkan Kasir)', async () => {
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-devices').click();
    await page.getByLabel('Nama outlet baru').fill('Cabang Kemang UAT');
    await page.getByLabel('Alamat (opsional)').fill('Jl. Kemang Raya No. 8');
    await page.getByRole('button', { name: /Tambah outlet|Simpan outlet/i }).click();
    await page.getByTestId('outlet-setup-status').filter({ hasText: /Cabang Kemang UAT|tersimpan|dibuat/i }).waitFor({ timeout: 10000 });
  }, '18-devices-team.png');

  // 19. Training, Connect AI & Close Cashier Shift + Verify UUIDs across all APIs
  await runStep(page, 19, 'Pelatihan, Hubungkan AI, Tutup Shift & Verifikasi Semua UUID', async () => {
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-training').click();
    await page.getByTestId('team-training').waitFor();
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-connect-ai').click();
    await page.getByText('/mcp', { exact: false }).first().waitFor();

    // Close open cashier shift
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-shifts').click();
    const expectedText = await page.getByTestId('shift-expected').textContent();
    const expectedNum = expectedText.replace(/[^\d]/g, '');
    await page.getByLabel('Kas fisik saat tutup (Rp)').fill(expectedNum);
    await page.getByTestId('shift-close').click();
    await page.locator('[data-testid="shift-report-status"]:text-is("Selesai")').waitFor();

    // Verify every transaction/entity returned by APIs has a strict UUIDv7
    const sales = (await apiGet('/api/v1/sales')).sales;
    assert.ok(sales.length >= 5, `Expected >=5 sales, got ${sales.length}`);
    for (const s of sales) {
      assert.match(s.id, UUID_RE, `Sale ID not UUIDv7: ${s.id}`);
      assert.match(s.merchant_id, UUID_RE, `Merchant ID not UUIDv7: ${s.merchant_id}`);
      assert.match(s.outlet_id, UUID_RE, `Outlet ID not UUIDv7: ${s.outlet_id}`);
    }
    const journals = (await apiGet('/api/v1/finance/journals')).journals;
    assert.ok(journals.length >= 5);
    for (const j of journals) {
      assert.match(j.id, UUID_RE, `Journal ID not UUIDv7: ${j.id}`);
    }
    const ledger = (await apiGet('/api/v1/inventory/ledger')).movements;
    assert.ok(ledger.length >= 5);
    for (const m of ledger) {
      assert.match(m.id, UUID_RE, `Inventory movement ID not UUIDv7: ${m.id}`);
    }
  }, '19-shift-closed-and-verified.png');

  assert.deepEqual(pageErrors, [], `Uncaught page errors: ${pageErrors.join('; ')}`);
  assert.deepEqual(consoleErrors, [], `Unexpected console errors: ${consoleErrors.join('; ')}`);

  const rawVideo = await page.video().path();
  await context.close();
  videoPath = join(OUT_DIR, 'uat-all-features.webm');
  renameSync(rawVideo, videoPath);
  writeFileSync(join(OUT_DIR, 'uat-results.json'), JSON.stringify({ results, videoPath, pageErrors, consoleErrors }, null, 2));

  console.log(`\nALL 19/19 UAT FEATURE GROUPS PASSED! Zero console/page errors.`);
  console.log(`Recorded Playwright video: ${videoPath}\n`);
} finally {
  await browser.close();
}
