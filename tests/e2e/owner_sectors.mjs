import { attachProductPhoto } from '../support/product-photo.mjs';
import {chromium} from 'playwright-core';
import assert from 'node:assert/strict';
(async()=>{const browser=await chromium.launch({channel:'chrome'});try{
for(const sector of ['food_beverage','retail','minimarket','laundry','carwash','salon']){
const pageA=await browser.newPage({viewport:{width:390,height:844},isMobile:true,hasTouch:true});pageA.setDefaultTimeout(6000);
const BASE_URL='http://127.0.0.1:8797',suffix=Date.now().toString(36),ownerEmail=suffix+'@newsystem-pos.test',ownerPassword='Demo'+suffix+'!34';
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

    const openLearning = async () => {
      const summary=pageA.getByText("Level Up, pelatihan & kemitraan",{exact:true});
      await summary.waitFor();
      if (!await pageA.locator('.level-tile').isVisible()) await summary.click();
    };
    await openLearning();
    await pageA.locator('.level-tile').getByText(/XP/).first().waitFor();
    assert.equal(await pageA.evaluate(()=>document.documentElement.scrollWidth),390);
    if(process.env.NS_CAPTURE && sector==="laundry") await pageA.screenshot({path:"/tmp/ns-home.png"});
    const [inputs,expected]={
      food_beverage:[[80000,5000,10,20000],"Rp8.500"],
      retail:[[4,2,3,10000],"Rp110.000"],
      minimarket:[[12,3,6,24],"42 unit"],
      laundry:[["3,7",3,10000,20000],"Rp17.000"],
      carwash:[[50000,20,2,0],"Rp5.000"],
      salon:[[50000,40,100000,10],"Rp30.000"]
    }[sector];
    await pageA.locator('.practice summary').click();
    for(const [i,value] of inputs.entries()) await pageA.locator('.practice input').nth(i).fill(String(value));
    assert.ok((await pageA.locator('.practice output').innerText()).includes(expected));
    await pageA.locator(".learn-tile").click();
    const lesson=pageA.getByTestId("training-lesson").first();
    await lesson.waitFor();
    assert.equal(await lesson.getAttribute("data-lesson-id"),"praktik-"+sector);
    await lesson.locator("summary").click();
    const correct={food_beverage:"0",retail:"1",minimarket:"2",laundry:"1",salon:"0",carwash:"1"};
    await lesson.locator("select").selectOption(correct[sector]);
    await lesson.locator("button").click();
    await lesson.getByText(/Lulus · Nilai 100/).waitFor();
    await pageA.locator('.phone-dock').getByText("Beranda").click();
    await openLearning();
    await pageA.locator(".learn-tile").filter({hasText:"1/3 lulus"}).waitFor();
    await pageA.locator(".level-tile strong").filter({hasText:/[1-9][0-9]* XP/}).waitFor();
    if(sector==="food_beverage"){
        await pageA.locator(".partner-tile").click();
        await pageA.getByLabel("Judul pengajuan").fill("Pendampingan kedai kopi");
        await pageA.getByLabel("Kebutuhan dan hasil yang diharapkan").fill("Saya membutuhkan pendampingan menghitung harga per porsi dan menyusun rencana penjualan bulanan.");
        await pageA.getByText("Simpan draf pengajuan",{exact:true}).click();
        await pageA.getByText("Draf pengajuan tersimpan.",{exact:true}).waitFor();
        await pageA.locator('.phone-dock').getByText("Beranda").click();
    await openLearning();
        await pageA.locator(".partner-tile").filter({hasText:"Draf"}).waitFor();
        if(process.env.NS_CAPTURE)await pageA.screenshot({path:"/tmp/ns-level.png"});
        await pageA.locator('.coach-tile summary').filter({hasText:'Tanya AI'}).click();
        await pageA.locator('[data-coach]').click();
        await pageA.locator('.coach-tile output').last().getByText(/tersedia|Saran AI|gagal/).waitFor();
        for(const tile of ['.learn-tile','.partner-tile','.level-tile','.coach-tile button']){
            await pageA.locator(tile).first().click();
            await pageA.getByTestId("owner-home").waitFor({state:"hidden"});
            await pageA.locator('.phone-dock').getByText("Beranda").click();
    await openLearning();
        }
    }
    await pageA.setViewportSize({width: 390, height: 844});
    await pageA.locator(".phone-dock").getByText("Produk").click();
    await pageA.locator(".phone-add").click();
    const unit=await pageA.getByPlaceholder("Satuan (pcs/cup/kg)").inputValue();
    await pageA.fill('[data-testid="input-prod-sku"]', "KOPI-E2E");
    await pageA.fill('[data-testid="input-prod-name"]', ({laundry:'Cuci reguler',salon:'Potong rambut',retail:'Kabel',minimarket:'Susu',food_beverage:'Kopi',carwash:'Cuci premium'})[sector]);
    await pageA.fill('[data-testid="input-prod-price"]', "25000");
    const isService=['laundry','carwash','salon'].includes(sector);
    assert.equal(await pageA.getByTestId("product-kind").inputValue(),isService?"service":"goods");
    if(!isService) await pageA.fill('[data-testid="input-prod-cost"]', "10000");
    if(!isService) await pageA.fill('[data-testid="input-prod-stock"]', "10");
    await attachProductPhoto(pageA);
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
    await pageA.getByText('Bagikan ke tim',{exact:true}).click();
    const board = pageA.locator('.outlet-board');
    await board.locator('article').getByText('Order 03').waitFor();
    assert.equal(await pageA.evaluate(()=>document.documentElement.scrollWidth),390);
    if (sector==='food_beverage') {
        const kitchen = await browser.newPage({viewport:{width:360,height:800},isMobile:true,hasTouch:true});
        kitchen.setDefaultTimeout(8000);
        kitchen.on('pageerror',e=>errors.push(String(e)));
        try {
            await kitchen.goto(BASE_URL+'/app');
            await kitchen.getByTestId('auth-tab-login').click();
            await kitchen.getByTestId('input-email').fill(ownerEmail);
            await kitchen.getByTestId('input-password').fill(ownerPassword);
            await kitchen.getByTestId('input-device-name').fill('HP dapur');
            await kitchen.getByTestId('btn-auth-submit').click();
            await kitchen.locator('.phone-dock').getByText('Kasir').click();
            await kitchen.locator('.orders summary').click();
            const remote = kitchen.locator('.outlet-board');
            await remote.getByText('Muat ulang',{exact:true}).click();
            await remote.getByText('→ Siap disajikan').click();
            await remote.getByText('Siap disajikan',{exact:true}).waitFor();
            assert.equal(await kitchen.locator('.ticket').count(),0);
            assert.equal(await kitchen.evaluate(()=>document.documentElement.scrollWidth),360);
            await board.getByText('Muat ulang',{exact:true}).click();
            await board.getByText('Siap disajikan',{exact:true}).waitFor();
        } finally {await kitchen.close()}
    }
    pageA.once('dialog',d=>d.accept());
    await board.getByText('Arsipkan').click();
    await board.locator('article').waitFor({state:'detached'});
    await pageA.getByText('Pindah ke kasir',{exact:true}).click();
    assert.equal(await pageA.locator('.qty-field').inputValue(),'3.7');
    await pageA.getByText('Promo & diskon',{exact:true}).click();
    await pageA.getByLabel('Diskon (Rp)').fill('2500');
    assert.match(await pageA.getByTestId('cart-grand-total').innerText(),/90\.000/);
    await pageA.getByLabel("Tambahkan pajak").check();
    await pageA.getByLabel("Tarif (%)").fill("10");
    assert.match(await pageA.getByTestId("cart-grand-total").innerText(),/99\.000/);
    await pageA.getByTestId("btn-checkout-cash").click();
    await pageA.getByTestId("receipt-modal").waitFor();
    await pageA.waitForFunction(()=>document.querySelector('[data-testid=receipt-number]')?.innerText.startsWith("NSP-"),null,{timeout:8000});
    if(isService) assert.match(await pageA.getByTestId("product-stock-KOPI-E2E").innerText(),/Per /);
    assert.deepEqual(errors,[]);
}catch(e){console.error(sector,String(e).slice(0,340),errors,(await pageA.locator('body').innerText()).slice(0,600));process.exitCode=1}await pageA.close()
}}finally{await browser.close()}})()
