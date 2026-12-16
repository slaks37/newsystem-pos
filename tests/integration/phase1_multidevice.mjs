#!/usr/bin/env node
/**
 * New System POS Phase 1 Multi-Device Integration & Security Verification Suite
 * Runs against the real compiled Rust Cloudflare Worker (workerd / wrangler dev --local)
 * with real D1 SQLite migrations and SQLite-backed Durable Objects WebSocket Hibernation.
 */

import assert from "node:assert/strict";
import crypto from "node:crypto";
import WebSocket from "ws";
import { testTarget } from '../support/test-target.mjs';

const { base, request, headers: qaHeaders, hosted } = await testTarget('http://127.0.0.1:8787');
const BASE_URL = base.origin;
const WS_BASE = BASE_URL.replace(/^http/, "ws");

function uid() {
  return crypto.randomUUID();
}

async function api(method, path, token = null, body = null) {
  const headers = { "Content-Type": "application/json" };
  if (token) headers["Authorization"] = `Bearer ${token}`;
  const res = await request(path, {
    method,
    headers,
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  let json = null;
  try {
    json = JSON.parse(text);
  } catch {
    json = { raw: text };
  }
  return { status: res.status, headers: res.headers, json };
}

function connectWs(token, extraQuery = "") {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(`${WS_BASE}/api/v1/realtime/ws?token=${encodeURIComponent(token)}${extraQuery}`,
      { headers: qaHeaders, handshakeTimeout: hosted ? 20000 : 6000 });
    const messages = [];
    const waiters = [];

    ws.on("message", (data) => {
      const str = data.toString();
      let parsed = str;
      try {
        parsed = JSON.parse(str);
      } catch {}
      messages.push(parsed);
      while (waiters.length > 0) {
        const idx = waiters.findIndex((w) => w.pred(parsed));
        if (idx === -1) break;
        const [w] = waiters.splice(idx, 1);
        clearTimeout(w.timer);
        w.resolve(parsed);
      }
    });

    const waitFor = (pred, timeoutMs = hosted ? 20000 : 6000) => {
      const existing = messages.find(pred);
      if (existing) return Promise.resolve(existing);
      return new Promise((res, rej) => {
        const timer = setTimeout(() => rej(new Error(`Timed out waiting for WS message. Received: ${JSON.stringify(messages)}`)), timeoutMs);
        waiters.push({ pred, resolve: res, timer });
      });
    };

    ws.on("open", () => resolve({ ws, messages, waitFor }));
    ws.on("error", (err) => reject(err));
    ws.on("unexpected-response", (_req, res) => {
      reject(Object.assign(new Error(`WS upgrade rejected with HTTP ${res.statusCode}`), { statusCode: res.statusCode }));
    });
  });
}

const results = [];
async function step(name, fn) {
  const start = Date.now();
  try {
    const detail = await fn();
    const ms = Date.now() - start;
    results.push({ name, pass: true, ms, detail });
    console.log(`  [PASS] ${name} (${ms}ms) ${detail ? "— " + detail : ""}`);
  } catch (err) {
    const ms = Date.now() - start;
    results.push({ name, pass: false, ms, error: err.message });
    console.error(`  [FAIL] ${name} (${ms}ms): ${err.message}`);
    throw err;
  }
}

async function main() {
  console.log(`\n=== New System POS Phase 1 Multi-Device Integration Suite (${BASE_URL}) ===\n`);
  const runSuffix = Date.now().toString(36);

  let authA, authB, authTenant2;
  let wsA, wsB;
  let kopiProd, rotiProd;
  let sale1Cmd, sale1Resp, sale2Cmd, sale2Resp;

  await step("1. Health check & D1 connectivity", async () => {
    const res = await api("GET", "/api/v1/health");
    assert.equal(res.status, 200);
    assert.equal(res.json.d1_connected, true);
    assert.deepEqual(res.headers.get("cache-control").split(",").map(value => value.trim()).sort(), ["no-store", "private"]);
    return `version=${res.json.version}`;
  });

  await step("2. Register Merchant A (Owner Device A) & Merchant B (Isolated Tenant)", async () => {
    const regA = await api("POST", "/api/v1/auth/register", null, {
      merchant_name: `Kopi New System POS ${runSuffix}`,
      outlet_name: "Cabang Sudirman",
      sector: "food_beverage",
      owner_name: "Budi Pemilik",
      email: `owner-a-${runSuffix}@newsystem-pos.test`,
      password: "NewSystemPosPassword2026!",
      device_name: "Device A - Kasir Utama",
    });
    assert.equal(regA.status, 201, JSON.stringify(regA.json));
    authA = regA.json;

    const regB = await api("POST", "/api/v1/auth/register", null, {
      merchant_name: `Mart Lain ${runSuffix}`,
      outlet_name: "Cabang Terpisah",
      sector: "retail",
      owner_name: "Andi Kompetitor",
      email: `owner-b-${runSuffix}@newsystem-pos.test`,
      password: "NewSystemPosPassword2026!",
      device_name: "Device Merchant B",
    });
    assert.equal(regB.status, 201, JSON.stringify(regB.json));
    authTenant2 = regB.json;

    assert.notEqual(authA.merchant_id, authTenant2.merchant_id);
    return `merchantA=${authA.merchant_id.slice(0, 8)} merchantB=${authTenant2.merchant_id.slice(0, 8)}`;
  });

  await step("3. Pair Device B (Cashier) to Merchant A same outlet", async () => {
    const pair = await api("POST", "/api/v1/auth/devices/pair", authA.token, {
      name: "Sari Kasir",
      email: `cashier-b-${runSuffix}@newsystem-pos.test`,
      password: "CashierPassword2026!",
      role: "cashier",
      device_name: "Device B - Tablet Kasir 2",
    });
    assert.equal(pair.status, 201, JSON.stringify(pair.json));
    authB = pair.json;
    assert.equal(authB.merchant_id, authA.merchant_id);
    assert.equal(authB.outlet_id, authA.outlet_id);
    assert.equal(authB.role, "cashier");
    return `deviceB=${authB.device_id.slice(0, 8)} role=${authB.role}`;
  });

  await step("4. Connect Device A & Device B to OutletCoordinator DO WebSocket Hibernation", async () => {
    wsA = await connectWs(authA.token);
    const connA = await wsA.waitFor((m) => m && m.kind === "Connected");
    assert.equal(connA.outlet_id, authA.outlet_id);

    wsB = await connectWs(authB.token);
    const connB = await wsB.waitFor((m) => m && m.kind === "Connected");
    assert.equal(connB.outlet_id, authA.outlet_id);
    assert.ok(connB.connected_peers >= 2, `Expected >=2 peers, got ${connB.connected_peers}`);

    // Test WebSocket Hibernation auto-response ("ping" -> "pong")
    wsA.ws.send("ping");
    const pong = await wsA.waitFor((m) => m === "pong");
    assert.equal(pong, "pong");
    return `peers=${connB.connected_peers}, ping/pong=OK`;
  });

  await step("5. Create products on Device A & verify real-time sync + identical catalog on Device B", async () => {
    const p1 = await api("POST", "/api/v1/catalog/products", authA.token, {
      idempotency_key: uid(),
      sku: "KOPI-01",
      barcode: "8991001001",
      name: "Es Kopi Susu Gula Aren",
      category: "Minuman",
      unit: "cup",
      price_idr: 22000,
      cost_idr: 8500,
      opening_stock_milli: 10000,
      min_stock_milli: 2000,
    });
    assert.equal(p1.status, 201, JSON.stringify(p1.json));
    kopiProd = p1.json.product;

    const evB1 = await wsB.waitFor((m) => m?.kind === "Event" && m.event?.event_type === "ProductCreated" && m.event?.entity_id === kopiProd.id);
    assert.equal(evB1.event.outlet_seq, 1);

    const p2 = await api("POST", "/api/v1/catalog/products", authA.token, {
      idempotency_key: uid(),
      sku: "ROTI-01",
      barcode: "8991001002",
      name: "Roti Bakar Cokelat",
      category: "Makanan",
      unit: "porsi",
      price_idr: 15000,
      cost_idr: 6000,
      opening_stock_milli: 5000,
      min_stock_milli: 1000,
    });
    assert.equal(p2.status, 201, JSON.stringify(p2.json));
    rotiProd = p2.json.product;

    const evB2 = await wsB.waitFor((m) => m?.kind === "Event" && m.event?.event_type === "ProductCreated" && m.event?.entity_id === rotiProd.id);
    assert.equal(evB2.event.outlet_seq, 2);

    const catA = await api("GET", "/api/v1/catalog/products", authA.token);
    const catB = await api("GET", "/api/v1/catalog/products", authB.token);
    assert.equal(catA.json.products.length, 2);
    assert.deepEqual(catA.json.products, catB.json.products);
    return `2 products synced live (seq 1..2)`;
  });

  await step("6. Enforce server-side RBAC: block cashier product create, price override & unauthorized discount", async () => {
    const forbidProd = await api("POST", "/api/v1/catalog/products", authB.token, {
      idempotency_key: uid(),
      sku: "ILLEGAL-01",
      barcode: null,
      name: "Illegal Item",
      category: "Test",
      unit: "pcs",
      price_idr: 1000,
      cost_idr: 500,
      opening_stock_milli: 1000,
      min_stock_milli: 0,
    });
    assert.equal(forbidProd.status, 403);

    const forbidPrice = await api("POST", "/api/v1/sync/push", authB.token, {
      transaction_id: uid(),
      idempotency_key: uid(),
      client_created_at: new Date().toISOString(),
      was_offline: false,
      items: [{ product_id: kopiProd.id, quantity_milli: 1000, discount_idr: 0, custom_unit_price_idr: 1000 }],
      order_discount_idr: 0,
      tax_bps: 0,
      cash_tendered_idr: 50000,
      note: null,
    });
    assert.equal(forbidPrice.status, 403);

    const forbidDiscount = await api("POST", "/api/v1/sync/push", authB.token, {
      transaction_id: uid(),
      idempotency_key: uid(),
      client_created_at: new Date().toISOString(),
      was_offline: false,
      items: [{ product_id: kopiProd.id, quantity_milli: 1000, discount_idr: 5000, custom_unit_price_idr: null }],
      order_discount_idr: 0,
      tax_bps: 0,
      cash_tendered_idr: 50000,
      note: null,
    });
    assert.equal(forbidDiscount.status, 403);
    return `all 3 unauthorized mutations rejected (403)`;
  });

  const growthPath = '/api/v1/growth/profile';
  let growthTarget;
  await step('Owner starts a growth target with a WIB period and a missing baseline', async () => {
    assert.equal((await api('GET', growthPath)).status, 401);
    assert.equal((await api('GET', growthPath, authB.token)).status, 403);
    const empty = await api('GET', growthPath, authA.token);
    assert.equal(empty.status, 200, JSON.stringify(empty.json));
    assert.equal(empty.json.net_sales_idr, null);
    assert.equal(empty.json.first_sale, null);
    const day = new Date(empty.json.period_end + 'T00:00:00Z');
    const due = new Date(day.getTime() + 86_400_000).toISOString().slice(0, 10);
    const input = {
      idempotency_key: uid(), label: 'Target omzet bersih', target_idr: 50_000,
      starts_on: empty.json.period_end, due_on: due,
    };
    const results = await Promise.all([1, 2].map(() =>
      api('POST', '/api/v1/growth/targets', authA.token, input)));
    assert.deepEqual(results.map((result) => result.status).sort(), [200, 201]);
    growthTarget = results[0].json;
    assert.equal(results[1].json.id, growthTarget.id);
    assert.equal(growthTarget.baseline_idr, null);
    assert.equal(growthTarget.progress_idr, null);
    assert.equal((await api('POST', '/api/v1/growth/targets', authA.token, {
      ...input, target_idr: 60_000,
    })).status, 409);
    return 'Owner-only target was created once, with comparable dates and no invented baseline';
  });

  await step("7. Online cash sale on Device A -> atomic D1 commit -> live WS update on Device B", async () => {
    const txId = uid();
    sale1Cmd = {
      transaction_id: txId,
      idempotency_key: txId,
      client_created_at: new Date().toISOString(),
      was_offline: false,
      items: [{ product_id: kopiProd.id, quantity_milli: 2000, discount_idr: 0, custom_unit_price_idr: null }],
      order_discount_idr: 0,
      tax_bps: 1100, // 11% PPN -> 44000 + 4840 = 48840
      cash_tendered_idr: 50000,
      note: "Online cash sale test",
    };
    const res = await api("POST", "/api/v1/sync/push", authA.token, sale1Cmd);
    assert.equal(res.status, 201, JSON.stringify(res.json));
    sale1Resp = res.json;
    assert.equal(sale1Resp.deduplicated, false);
    assert.equal(sale1Resp.transaction.grand_total_idr, 48840);
    assert.equal(sale1Resp.transaction.tax_idr, 4840);
    assert.equal(sale1Resp.transaction.total_cogs_idr, 17000);
    assert.equal(sale1Resp.transaction.gross_profit_idr, 27000);
    assert.equal(sale1Resp.transaction.change_idr, 1160);

    const evB = await wsB.waitFor((m) => m?.kind === "Event" && m.event?.event_type === "SaleCompleted" && m.event?.entity_id === txId);
    assert.equal(evB.event.outlet_seq, sale1Resp.outlet_seq);
    const updatedKopi = evB.event.payload.updated_stock.find((s) => s.product_id === kopiProd.id);
    assert.equal(updatedKopi.stock_milli, 8000);
    return `receipt=${sale1Resp.transaction.receipt_number}, total=Rp48.840, stock=8`;
  });

  await step("8. Replay identical sale (idempotency) -> zero duplicate transaction or stock deduction", async () => {
    const replay = await api("POST", "/api/v1/sync/push", authA.token, sale1Cmd);
    assert.equal(replay.status, 200);
    assert.equal(replay.json.deduplicated, true);
    assert.equal(replay.json.transaction.receipt_number, sale1Resp.transaction.receipt_number);
    assert.equal(replay.json.outlet_seq, sale1Resp.outlet_seq);

    const cat = await api("GET", "/api/v1/catalog/products", authA.token);
    const kopi = cat.json.products.find((p) => p.id === kopiProd.id);
    assert.equal(kopi.stock_milli, 8000, "Replay must NOT double-deduct stock");
    const growth = (await api('GET', growthPath, authA.token)).json;
    assert.equal(growth.confirmed_sales, 1);
    assert.equal(growth.net_sales_idr, 44_000);
    assert.equal(growth.first_sale.evidence_sale_id, sale1Cmd.transaction_id);
    assert.equal(growth.first_sale.xp, 50);
    assert.equal(growth.targets[0].progress_idr, 44_000);
    return `deduplicated=true, stock still 8`;
  });

  await step("9. Offline sale sync + missed-event cursor recovery on Device B", async () => {
    const seqBeforeDisconnect = sale1Resp.outlet_seq;
    // Disconnect Device B WS to simulate missed real-time broadcast
    wsB.ws.close();

    const tx2Id = uid();
    sale2Cmd = {
      transaction_id: tx2Id,
      idempotency_key: tx2Id,
      client_created_at: new Date().toISOString(),
      was_offline: true,
      items: [{ product_id: rotiProd.id, quantity_milli: 3000, discount_idr: 0, custom_unit_price_idr: null }],
      order_discount_idr: 0,
      tax_bps: 0,
      cash_tendered_idr: 50000,
      note: "Offline cash sale synced on reconnect",
    };
    const push2 = await api("POST", "/api/v1/sync/push", authA.token, sale2Cmd);
    assert.equal(push2.status, 201, JSON.stringify(push2.json));
    sale2Resp = push2.json;
    assert.equal(sale2Resp.transaction.was_offline, true);
    assert.equal(sale2Resp.transaction.grand_total_idr, 45000);

    // Replay offline push -> exactly once
    const replay2 = await api("POST", "/api/v1/sync/push", authA.token, sale2Cmd);
    assert.equal(replay2.status, 200);
    assert.equal(replay2.json.deduplicated, true);

    // Device B reconnects and pulls missed events via cursor
    const pull = await api("GET", `/api/v1/sync/pull?after_seq=${seqBeforeDisconnect}`, authB.token);
    assert.equal(pull.status, 200);
    assert.equal(pull.json.events.length, 1);
    assert.equal(pull.json.events[0].entity_id, tx2Id);
    assert.equal(pull.json.events[0].outlet_seq, sale2Resp.outlet_seq);
    const growth = (await api('GET', growthPath, authA.token)).json;
    assert.equal(growth.confirmed_sales, 2);
    assert.equal(growth.first_sale.evidence_sale_id, sale1Cmd.transaction_id);
    assert.equal(growth.targets[0].progress_idr, 89_000);
    return `offline receipt=${sale2Resp.transaction.receipt_number}, missed event pulled via cursor`;
  });

  await step("10. Authorized refund reverses inventory & double-entry journal (blocked for cashier)", async () => {
    const cashierRefund = await api("POST", `/api/v1/sales/${sale2Cmd.transaction_id}/refund`, authB.token, {
      idempotency_key: uid(),
      reason: "Unauthorized cashier attempt",
    });
    assert.equal(cashierRefund.status, 403);

    const ownerRefund = await api("POST", `/api/v1/sales/${sale2Cmd.transaction_id}/refund`, authA.token, {
      idempotency_key: uid(),
      reason: "Pelanggan batal pesanan",
    });
    assert.equal(ownerRefund.status, 200, JSON.stringify(ownerRefund.json));
    assert.equal(ownerRefund.json.refunded_amount_idr, 45000);

    const cat = await api("GET", "/api/v1/catalog/products", authA.token);
    const roti = cat.json.products.find((p) => p.id === rotiProd.id);
    assert.equal(roti.stock_milli, 5000, "Refund must restore full stock from 2 back to 5");
    const growth = (await api('GET', growthPath, authA.token)).json;
    assert.equal(growth.confirmed_sales, 1);
    assert.equal(growth.net_sales_idr, 44_000);
    assert.equal(growth.targets[0].progress_idr, 44_000);
    assert.equal(growth.first_sale.evidence_sale_id, sale1Cmd.transaction_id);
    const otherBusiness = (await api('GET', growthPath, authTenant2.token)).json;
    assert.equal(otherBusiness.first_sale, null);
    assert.deepEqual(otherBusiness.targets, []);
    const archive = '/api/v1/growth/targets/' + growthTarget.id + '/archive';
    assert.equal((await api('POST', archive, authTenant2.token)).status, 404);
    assert.equal((await api('POST', archive, authA.token)).status, 200);
    assert.equal((await api('POST', archive, authA.token)).status, 200);
    assert.deepEqual((await api('GET', growthPath, authA.token)).json.targets, []);
    return `refunded Rp45.000, ROTI-01 restored to 5`;
  });

  await step("11. Financial & inventory ledger reconciliation proof", async () => {
    const rep = await api("GET", "/api/v1/reports/summary", authA.token);
    assert.equal(rep.status, 200, JSON.stringify(rep.json));
    const r = rep.json;
    assert.equal(r.sales_count, 1);
    assert.equal(r.refunded_count, 1);
    assert.equal(r.gross_sales_idr, 89000);
    assert.equal(r.returns_idr, 45000);
    assert.equal(r.net_revenue_idr, 44000);
    assert.equal(r.total_cogs_idr, 17000);
    assert.equal(r.gross_profit_idr, 27000);
    assert.equal(r.tax_collected_idr, 4840);
    assert.equal(r.cash_balance_idr, 48840);
    assert.equal(r.inventory_value_idr, 98000); // (8 * 8500) + (5 * 6000) = 68000 + 30000
    assert.equal(r.trial_balance_balanced, true);
    assert.equal(r.trial_balance_debit_idr, r.trial_balance_credit_idr);
    assert.equal(r.inventory_ledger_reconciled, true);
    assert.equal(r.inventory_discrepancy_count, 0);
    return `Debit=Credit=Rp${r.trial_balance_debit_idr.toLocaleString("id-ID")}, 0 stock discrepancies`;
  });

  await step("12. Strict cross-tenant isolation & forged token rejection", async () => {
    const catT2 = await api("GET", "/api/v1/catalog/products", authTenant2.token);
    assert.equal(catT2.status, 200);
    assert.equal(catT2.json.products.length, 0, "Tenant B must never see Tenant A products");

    const repT2 = await api("GET", "/api/v1/reports/summary", authTenant2.token);
    assert.equal(repT2.status, 200);
    assert.equal(repT2.json.net_revenue_idr, 0);

    // Tenant B attempts to sell Tenant A's product
    const crossSale = await api("POST", "/api/v1/sync/push", authTenant2.token, {
      transaction_id: uid(),
      idempotency_key: uid(),
      client_created_at: new Date().toISOString(),
      was_offline: false,
      items: [{ product_id: kopiProd.id, quantity_milli: 1000, discount_idr: 0, custom_unit_price_idr: null }],
      order_discount_idr: 0,
      tax_bps: 0,
      cash_tendered_idr: 50000,
      note: null,
    });
    assert.equal(crossSale.status, 404);

    // Tenant B attempts cross-tenant WS subscription to Tenant A outlet
    let wsBlocked = false;
    try {
      await connectWs(
        authTenant2.token,
        `&merchant_id=${encodeURIComponent(authA.merchant_id)}&outlet_id=${encodeURIComponent(authA.outlet_id)}`
      );
    } catch (err) {
      assert.equal(err.statusCode, 403);
      wsBlocked = true;
    }
    assert.equal(wsBlocked, true, "Cross-tenant WS subscribe must be rejected with 403");

    // Forged token rejected
    const forged = await api("GET", "/api/v1/catalog/products", authA.token.slice(0, -4) + "XXXX");
    assert.equal(forged.status, 401);
    return `0 cross-tenant leaks; WS hijack=403; forged token=401`;
  });

  wsA.ws.terminate();
  console.log(`\nALL ${results.length}/${results.length} PHASE 1 INTEGRATION TESTS PASSED!\n`);
  process.exit(0);
}

main().catch((err) => {
  console.error("\nIntegration suite failed:", err);
  process.exit(1);
});
