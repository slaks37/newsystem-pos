#!/usr/bin/env node
import { attachProductPhoto } from '../support/product-photo.mjs';
/**
 * New System POS Phase 1 Real Browser End-to-End Verification (Device A & Device B in Google Chrome)
 * Proves the complete offline-first Leptos CSR WASM + IndexedDB + Service Worker +
 * Cloudflare Worker D1 + Durable Object WebSocket Hibernation user journey.
 */

import assert from "node:assert/strict";
import { chromium } from "playwright-core";
import { testTarget } from '../support/test-target.mjs';
import { serviceWorkerUpgradeProxy } from '../support/sw-upgrade-proxy.mjs';

const { base, hosted, grantBrowserAccess } = await testTarget('http://127.0.0.1:8787');
const CHROME_PATH =
  process.env.CHROME_PATH || "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

async function main() {
  const upgrade = !hosted && process.env.NEWSYSTEM_POS_TEST_SW_UPGRADE === '1';
  const proxy = upgrade ? await serviceWorkerUpgradeProxy(base) : null;
  const BASE_URL = proxy?.origin ?? base.origin;
  console.log(`\n=== New System POS Phase 1 Dual-Device Chrome E2E Suite (${BASE_URL}) ===\n`);
  const suffix = Date.now().toString(36);
  const ownerEmail = `e2e-${suffix}@newsystem-pos.test`;
  const ownerPassword = "E2ePassword2026!";

  const browser = await chromium.launch({
    executablePath: CHROME_PATH,
    headless: true,
  }).catch(async (error) => { await proxy?.close(); throw error; });

  const ctxA = await browser.newContext({ viewport: { width: 1280, height: 860 } });
  const ctxB = await browser.newContext({ viewport: { width: 1280, height: 860 } });
  await Promise.all([grantBrowserAccess(ctxA), grantBrowserAccess(ctxB)]);
  const pageA = await ctxA.newPage();
  const pageB = await ctxB.newPage();

  const consoleErrors = [];
  pageA.on("pageerror", (e) => consoleErrors.push(`A: ${e.message}`));
  pageB.on("pageerror", (e) => consoleErrors.push(`B: ${e.message}`));

  try {
    if (proxy) {
      await pageA.goto(BASE_URL + '/robots.txt');
      await pageA.evaluate(() => new Promise((resolve, reject) => {
        const open = indexedDB.open('fixture_os_local_v1', 1);
        open.onupgradeneeded = () => {
          for (const store of ['kv_meta','products','tx_outbox','transactions','applied_events']) {
            open.result.createObjectStore(store);
          }
        };
        open.onerror = () => reject(open.error);
        open.onsuccess = () => { open.result.close(); resolve(); };
      }));
    }
    // 1. Device A opens New System POS Leptos WASM app (/app) & registers merchant outlet
    console.log("  [1/7] Device A loads Leptos WASM app and registers merchant...");
    await pageA.goto(`${BASE_URL}/app`, { waitUntil: "networkidle" });
    await pageA.waitForSelector('[data-testid="input-merchant-name"]', { timeout: 15000 });
    await pageA.fill('[data-testid="input-merchant-name"]', `Kedai E2E ${suffix}`);
    await pageA.fill('[data-testid="input-outlet-name"]', "Outlet Kemang");
    await pageA.selectOption('[data-testid="select-sector"]', "food_beverage");
    await pageA.fill('[data-testid="input-owner-name"]', "Dina Owner");
    await pageA.fill('[data-testid="input-email"]', ownerEmail);
    await pageA.fill('[data-testid="input-password"]', ownerPassword);
    await pageA.fill('[data-testid="input-device-name"]', "Device A (Owner)");
    await pageA.click('[data-testid="btn-auth-submit"]');
    await pageA.waitForSelector('[data-testid="sync-status-badge"]', { timeout: 15000 });

    // Wait for Service Worker registration so offline reload works cleanly
    await pageA.evaluate(async () => {
      if ("serviceWorker" in navigator) {
        await navigator.serviceWorker.ready;
      }
    });

    // 2. Device A creates product KOPI-E2E (Rp25.000, HPP Rp10.000, stock 10)
    console.log("  [2/7] Device A creates product KOPI-E2E (Rp25.000, HPP Rp10.000, stock 10)...");
    await pageA.setViewportSize({width: 390, height: 844});
    await pageA.locator(".phone-dock").getByText("Produk").click();
    await pageA.locator(".phone-add").click();
    await pageA.fill('[data-testid="input-prod-sku"]', "KOPI-E2E");
    await pageA.fill('[data-testid="input-prod-name"]', "Kopi Tubruk Signature");
    await pageA.fill('[data-testid="input-prod-price"]', "25000");
    await pageA.fill('[data-testid="input-prod-cost"]', "10000");
    await pageA.fill('[data-testid="input-prod-stock"]', "10");
    await attachProductPhoto(pageA);
    await pageA.click('[data-testid="btn-create-product"]');
    const row = pageA.locator("section").filter({ hasText: "Daftar produk" }).locator("tbody tr").filter({ hasText: "KOPI-E2E" });
    await row.first().waitFor();
    const search = pageA.getByLabel("Cari produk", { exact: true });
    await search.fill("missing-product");
    await row.first().waitFor({ state: "hidden" });
    await search.fill("kopi-e2e");
    await row.first().waitFor();
    const low = pageA.getByRole("button", { name: /Stok menipis/ });
    await low.click();
    await row.first().waitFor({ state: "hidden" });
    await low.click();
    await row.first().waitFor();
    await pageA.setViewportSize({ width: 390, height: 844 });
    assert.ok(await pageA.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await pageA.locator(".desk-toggle").click();
    await pageA.click('[data-testid="tab-sell"]');
    await pageA.locator(".desk-nav").waitFor({ state: "hidden" });

    await pageA.waitForSelector('[data-testid="product-stock-KOPI-E2E"]', { timeout: 10000 });
    assert.match(await pageA.textContent('[data-testid="product-stock-KOPI-E2E"]'), /Stok: 10/);

    // 3. Device B signs in to the same merchant outlet and loads identical catalog
    console.log("  [3/7] Device B connects to the same merchant outlet & loads catalog...");
    await pageB.goto(`${BASE_URL}/app`, { waitUntil: "networkidle" });
    await pageB.waitForSelector('[data-testid="auth-tab-login"]', { timeout: 15000 });
    await pageB.click('[data-testid="auth-tab-login"]');
    await pageB.fill('[data-testid="input-email"]', ownerEmail);
    await pageB.fill('[data-testid="input-password"]', ownerPassword);
    await pageB.fill('[data-testid="input-device-name"]', "Device B (Kasir 2)");
    await pageB.click('[data-testid="btn-auth-submit"]');
    await pageB.waitForSelector('[data-testid="product-stock-KOPI-E2E"]', { timeout: 15000 });
    assert.match(await pageB.textContent('[data-testid="product-stock-KOPI-E2E"]'), /Stok: 10/);

    if (proxy) {
      const names = () => indexedDB.databases().then(rows => rows.map(row => row.name));
      assert.deepEqual(await pageA.evaluate(names), ['fixture_os_local_v1']);
      assert.deepEqual(await pageB.evaluate(names), ['newsystem_pos_local_v1']);
    }
    // 4. Device A completes an ONLINE cash sale (2 x KOPI-E2E = Rp50.000) -> Device B updates LIVE!
    console.log("  [4/7] Device A completes online cash sale (2x) -> Device B receives live WS update...");
    await pageA.click('[data-testid="product-card-KOPI-E2E"]');
    await pageA.click('[data-testid="product-card-KOPI-E2E"]');
    await pageA.getByTestId("phone-cart").click();
    await pageA.getByTestId("input-cash-tendered").fill("40000");
    assert.match(await pageA.getByTestId("cash-preview").innerText(), /Kurang.*10.000/);
    await pageA.getByTestId("input-cash-tendered").fill("100000");
    assert.match(await pageA.getByTestId("cash-preview").innerText(), /Kembalian.*50.000/);
    await pageA.fill('[data-testid="input-cash-tendered"]', "50000");
    await pageA.click('[data-testid="btn-checkout-cash"]');
    await pageA.waitForSelector('[data-testid="receipt-modal"]', { timeout: 10000 });
    await pageA.waitForFunction(
      () => document.querySelector('[data-testid="receipt-number"]')?.textContent?.startsWith("NSP-"),
      { timeout: 10000 }
    );
    const onlineReceipt = await pageA.textContent('[data-testid="receipt-number"]');
    assert.match(onlineReceipt, /^NSP-000001/);
    await pageA.click('[data-testid="btn-close-receipt"]');

    // Verify Device B receives live stock drop 10 -> 8 WITHOUT page reload!
    await pageB.waitForFunction(
      () => document.querySelector('[data-testid="product-stock-KOPI-E2E"]')?.textContent?.includes("Stok: 8"),
      { timeout: 10000 }
    );
    console.log("        Device B updated live to Stok: 8 via Durable Object WebSocket!");

    await pageA.setViewportSize({ width: 1280, height: 860 });
    // 5. Device A goes OFFLINE -> completes offline cash sale (1 x KOPI-E2E = Rp25.000)
    console.log("  [5/7] Device A disconnects (Offline) & completes cash sale locally...");
    await ctxA.setOffline(true);
    await pageA.evaluate(() => window.dispatchEvent(new Event("offline")));
    await pageA.waitForFunction(
      () => document.querySelector('[data-testid="sync-status-badge"]')?.textContent?.includes("OFFLINE"),
      { timeout: 10000 }
    );

    await pageA.click('[data-testid="product-card-KOPI-E2E"]');
    await pageA.fill('[data-testid="input-cash-tendered"]', "30000");
    await pageA.click('[data-testid="btn-checkout-cash"]');
    await pageA.waitForSelector('[data-testid="receipt-modal"]', { timeout: 10000 });
    const offlineReceipt = await pageA.textContent('[data-testid="receipt-number"]');
    assert.match(offlineReceipt, /^LOKAL-/);
    await pageA.click('[data-testid="btn-close-receipt"]');
    await pageA.waitForSelector('[data-testid="outbox-pending-badge"]', { timeout: 10000 });
    assert.match(await pageA.textContent('[data-testid="outbox-pending-badge"]'), /1 menunggu sync/);
    assert.match(await pageA.textContent('[data-testid="product-stock-KOPI-E2E"]'), /Stok: 7/);

    // 6. Simulate Application Restart WHILE STILL OFFLINE (Service Worker + IndexedDB recovery!)
    console.log("  [6/7] Reloading Device A while offline to verify IndexedDB restart durability...");
    await pageA.reload({ waitUntil: "domcontentloaded" });
    await pageA.waitForSelector('[data-testid="outbox-pending-badge"]', { timeout: 15000 });
    assert.match(await pageA.textContent('[data-testid="outbox-pending-badge"]'), /1 menunggu sync/);
    assert.match(await pageA.textContent('[data-testid="product-stock-KOPI-E2E"]'), /Stok: 7/);
    if (proxy) {
      const names = await pageA.evaluate(() => caches.keys());
      assert.ok(names.includes('new-system-pos-shell-v3'));
      proxy.upgrade();
    }
    console.log("        Offline transaction survived browser restart intact in IndexedDB!");

    // 7. Reconnect Device A -> automatic exactly-once sync -> Device B receives Stok: 7 -> Reports reconcile!
    console.log("  [7/7] Reconnecting Device A -> auto-sync -> Device B & Owner Reports reconcile...");
    let quotaHit = false;
    await pageA.route('**/api/v1/sync/push', (route) => {
      quotaHit = true;
      return route.fulfill({ status: 429, contentType: 'application/json',
        body: JSON.stringify({ code: 'DAILY_QUOTA', message: 'Batas layanan sementara tercapai' }) });
    });
    await ctxA.setOffline(false);
    await pageA.evaluate(() => window.dispatchEvent(new Event("online")));
    await pageA.getByText(/Batas layanan sementara tercapai/).first().waitFor();
    await pageA.getByText("Kapasitas Terbatas", { exact: true }).first().waitFor();
    assert.ok(quotaHit);
    assert.equal(await pageA.locator('[data-testid="outbox-pending-badge"]').count(), 1);
    if (proxy) {
      await pageA.evaluate(async () => {
        const registration = await navigator.serviceWorker.ready;
        await registration.update();
      });
      await pageA.waitForFunction(async () => {
        const names = await caches.keys();
        return names.includes('new-system-pos-shell-v10') && !names.includes('new-system-pos-shell-v3');
      });
      await pageA.reload({ waitUntil: 'domcontentloaded' });
      await pageA.getByTestId('outbox-pending-badge').waitFor();
      assert.match(await pageA.getByTestId('outbox-pending-badge').textContent(), /1 menunggu sync/);
      console.log('        Service Worker v3-to-v10 update retained the IndexedDB queue.');
    }
    await pageA.unroute('**/api/v1/sync/push');
    await pageA.evaluate(() => window.dispatchEvent(new Event("online")));

    // Wait for outbox badge to disappear (0 pending)
    await pageA.waitForFunction(
      () => !document.querySelector('[data-testid="outbox-pending-badge"]'),
      { timeout: 15000 }
    );

    // Verify Device B receives Stok: 7 live via WebSocket!
    await pageB.waitForFunction(
      () => document.querySelector('[data-testid="product-stock-KOPI-E2E"]')?.textContent?.includes("Stok: 7"),
      { timeout: 15000 }
    );

    // Verify Owner Command Center Financial & Inventory Reconciliation on Device A
    await pageA.click('[data-testid="tab-reports"]');
    await pageA.waitForSelector('[data-testid="trial-balance-card"]', { timeout: 15000 });
    const revText = await pageA.textContent('[data-testid="kpi-revenue"]');
    const cogsText = await pageA.textContent('[data-testid="kpi-cogs"]');
    const gpText = await pageA.textContent('[data-testid="kpi-gross-profit"]');
    const tbText = await pageA.textContent('[data-testid="trial-balance-card"]');
    const invText = await pageA.textContent('[data-testid="inventory-reconcile-card"]');

    assert.match(revText, /Rp75\.000/);
    assert.match(cogsText, /Rp30\.000/);
    assert.match(gpText, /Rp45\.000/);
    assert.match(tbText, /SEIMBANG/);
    assert.match(invText, /TERREKONSILIASI/);
    if (await pageA.locator('.nav-more:not([open])').count()) await pageA.locator('.nav-more > summary').click();
    await pageA.getByTestId('tab-growth').click();
    await pageA.getByTestId('growth-first-sale').waitFor();
    assert.match(await pageA.getByTestId('growth-net-sales').innerText(), /75\.000/);
    const due = new Date(Date.now() + (24 + 7) * 60 * 60 * 1000).toISOString().slice(0, 10);
    await pageA.getByLabel('Nama target', { exact: true }).fill('Target dari perangkat kasir');
    await pageA.getByLabel('Omzet bersih tunai (Rp)').fill('75000');
    await pageA.getByLabel('Batas waktu (WIB)').fill(due);
    await pageA.getByRole('button', { name: 'Simpan target', exact: true }).click();
    await pageA.getByTestId('growth-target').getByText('Target tercapai').waitFor();
    await pageA.goto(BASE_URL + '/app/growth', { waitUntil: 'domcontentloaded' });
    await pageA.getByTestId('growth-target').getByText('Target dari perangkat kasir').waitFor();
    await pageA.getByRole('button', { name: 'Arsipkan target', exact: true }).click();
    await pageA.getByText('Belum ada target.', { exact: false }).waitFor();
    console.log('        Growth dashboard reflects synced sales, persists a target across navigation, and supports archival.');

    assert.equal(consoleErrors.length, 0, `Unexpected browser errors: ${consoleErrors.join("; ")}`);

    console.log("\nALL 7/7 DUAL-DEVICE CHROME E2E SCENARIOS PASSED!\n");
    console.log(`  Verified Revenue: Rp75.000 | COGS: Rp30.000 | Gross Profit: Rp45.000`);
    console.log(`  Verified Trial Balance: SEIMBANG | Inventory Ledger: TERREKONSILIASI`);
    console.log(`  Verified Offline Reload, Simulated Quota Recovery and Real-Time Device B Sync: PASS\n`);
  } finally {
    await browser.close();
    await proxy?.close();
  }
}

main().catch((err) => {
  console.error("\nBrowser E2E failed:", err);
  process.exit(1);
});
