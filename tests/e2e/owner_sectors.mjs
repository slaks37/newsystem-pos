import {chromium} from 'playwright-core';
import assert from 'node:assert/strict';
(async()=>{const browser=await chromium.launch({channel:'chrome'});try{
for(const sector of ['food_beverage','retail','minimarket','laundry','carwash','salon']){
const pageA=await browser.newPage({viewport:{width:390,height:844},isMobile:true,hasTouch:true});pageA.setDefaultTimeout(6000);
const BASE_URL='http://127.0.0.1:8797',suffix=Date.now().toString(36),ownerEmail=suffix+'@karsa.test',ownerPassword='Demo'+suffix+'!34';
const errors=[];pageA.on("pageerror",e=>errors.push(String(e)));try{
    await pageA.goto(`${BASE_URL}/app`, { waitUntil: "networkidle" });
    await pageA.waitForSelector('[data-testid="input-merchant-name"]', { timeout: 15000 });
    await pageA.fill('[data-testid="input-merchant-name"]', `Kedai E2E ${suffix}`);
    await pageA.fill('[data-testid="input-outlet-name"]', "Outlet Kemang");
    await pageA.selectOption('[data-testid="select-sector"]', sector);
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
    await pageA.locator('.level-tile').getByText(/XP/).first().waitFor();
    assert.equal(await pageA.evaluate(()=>document.documentElement.scrollWidth),390);
    if(process.env.NS_CAPTURE && sector==="laundry") await pageA.screenshot({path:"/tmp/ns-home.png"});
    if(sector==="food_beverage"){
        await pageA.locator('.coach-tile summary').click();
        await pageA.locator('[data-coach]').click();
        await pageA.locator('.coach-tile output').getByText(/tersedia|Saran AI|gagal/).waitFor();
        for(const tile of ['.learn-tile','.partner-tile','.level-tile','.coach-tile button']){
            await pageA.locator(tile).first().click();
            await pageA.getByTestId("owner-home").waitFor({state:"hidden"});
            await pageA.locator('.phone-dock').getByText("Beranda").click();
        }
    }
    await pageA.setViewportSize({width: 390, height: 844});
    await pageA.locator(".phone-dock").getByText("Produk").click();
    await pageA.locator(".phone-add").click();
    const unit=await pageA.getByPlaceholder("Satuan (pcs/cup/kg)").inputValue();
    await pageA.fill('[data-testid="input-prod-sku"]', "KOPI-E2E");
    await pageA.fill('[data-testid="input-prod-name"]', ({laundry:'Cuci reguler',salon:'Potong rambut',retail:'Kabel',minimarket:'Susu',food_beverage:'Kopi',carwash:'Cuci premium'})[sector]);
    await pageA.fill('[data-testid="input-prod-price"]', "25000");
    await pageA.fill('[data-testid="input-prod-cost"]', "10000");
    await pageA.fill('[data-testid="input-prod-stock"]', "10");
    await pageA.click('[data-testid="btn-create-product"]');

await pageA.locator('tbody tr').first().waitFor();
await pageA.locator('.phone-dock').getByText('Kasir').click();
await pageA.getByTestId('input-pos-search').fill('KOPI-E2E');
    await pageA.getByTestId('input-pos-search').press('Enter');

    await pageA.locator('.qty-field').fill('3,7');
    await pageA.locator('.qty-field').blur();
    await pageA.locator('.orders summary').click();
    await pageA.locator('.orders input').fill('Order 03');
    await pageA.getByText('Simpan keranjang',{exact:true}).click();
    await pageA.locator('.ticket button').first().click();
    await pageA.reload();
    await pageA.locator('.phone-dock').getByText('Kasir').click();
    await pageA.locator('.orders summary').click();
    await pageA.locator('.ticket').waitFor();
    if(process.env.NS_CAPTURE && sector==="laundry") await pageA.screenshot({path:"/tmp/ns-queue.png"});
    console.log(sector,unit,await pageA.locator('.ticket b').innerText());
    await pageA.getByText('Pindah ke kasir',{exact:true}).click();
    assert.equal(await pageA.locator('.qty-field').inputValue(),'3.7');
    await pageA.getByLabel('Diskon (Rp)').fill('2500');
    assert.match(await pageA.getByTestId('cart-grand-total').innerText(),/90\.000/);
    await pageA.getByLabel("Tambahkan pajak").check();
    await pageA.getByLabel("Tarif (%)").fill("10");
    assert.match(await pageA.getByTestId("cart-grand-total").innerText(),/99\.000/);
    await pageA.getByTestId("btn-checkout-cash").click();
    await pageA.getByTestId("receipt-modal").waitFor();
    await pageA.waitForFunction(()=>document.querySelector('[data-testid=receipt-number]')?.innerText.startsWith("NSP-"),null,{timeout:8000});
    assert.deepEqual(errors,[]);
}catch(e){console.error(sector,String(e).slice(0,340),errors);process.exitCode=1}await pageA.close()
}}finally{await browser.close()}})()
