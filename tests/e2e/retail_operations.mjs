import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8799');
const email = `retail-browser-${randomUUID()}@newsystem-pos.test`;
const password = `QA-${randomUUID()}!a`;
const date = '2026-12-29';

async function api(path, method, body, token) {
  const response = await target.request(path, {
    method,
    headers: { ...(token && { Authorization: `Bearer ${token}` }), ...(body && { 'Content-Type': 'application/json' }) },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  assert.ok(response.ok, `${method} ${path}: ${response.status}`);
  return response.json();
}

const { token } = await api('/api/v1/auth/register', 'POST', {
  merchant_name: 'Toko Bangunan QA', outlet_name: 'Cabang QA', sector: 'retail',
  owner_name: 'Pemilik', email, password, device_name: 'Fixture',
});
const supplier = await api('/api/v1/inventory/suppliers', 'POST', {
  idempotency_key: randomUUID(), code: 'NOTA-QA', name: 'Pemasok Bangunan',
}, token);
const catalog = () => api('/api/v1/catalog/products', 'GET', undefined, token);

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  headless: true,
});
const failures = [];
try {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await target.grantBrowserAccess(context);
  const page = await context.newPage();
  const proof = async (name, locator) => {
    if (process.env.PHOTO_PROOF_DIR) await locator.screenshot({style:'.phone-dock {visibility:hidden}',path:process.env.PHOTO_PROOF_DIR+'/'+name+'.png'});
  };
  page.on('pageerror', (error) => failures.push(error.message));
  await page.goto(new URL('/demo?sector=retail', target.base).href);
  await page.getByRole('button', { name: 'Masukkan Semen Merek A 50 kg ke keranjang' }).waitFor();
  await page.getByLabel('Jenis usaha').selectOption('minimarket');
  await page.getByRole('button', { name: 'Masukkan Beras 1 kg ke keranjang' }).waitFor();
  await page.goto(new URL('/app', target.base).href);
  await page.getByTestId('auth-tab-login').click();
  await page.getByTestId('input-email').fill(email);
  await page.getByTestId('input-password').fill(password);
  await page.getByTestId('input-device-name').fill('Chrome Toko Bangunan');
  await page.getByTestId('btn-auth-submit').click();
  await page.locator('.desk-toggle').click();
  await page.getByTestId('tab-catalog').click();
  await page.getByText('Impor katalog, menu, atau layanan', { exact: true }).click();
  await page.getByText(/Pilihan lain · Impor CSV/).click();
  const csv = page.getByLabel('Data CSV', { exact: true });
  const review = page.getByRole('button', { name: 'Pratinjau katalog' });
  const save = page.getByRole('button', { name: 'Simpan katalog' });
  const file = (name, mimeType, buffer) => ({ name, mimeType, buffer });
  await page.getByLabel('Berkas CSV').setInputFiles(file('toko.csv', 'text/csv', Buffer.from(
    '\uFEFFsku;nama;harga;kategori;merek;kode_barang;barcode;satuan;hpp\n' +
    'PIPA-QA;Pipa PVC;55000;Pipa;Merek A;PT-A;899555;sak;35000\n' +
    'PIPA-B;Pipa PVC B;53000;Pipa;Merek B;PT-B;;sak;34000'
  )));
  await page.getByText('CSV siap diperiksa.').waitFor();
  await review.click();
  await page.getByText('2 baris siap disimpan.').waitFor();
  await save.click();
  await page.getByText('2 baris tersimpan.', { exact: true }).waitFor();
  const pipe = (await catalog()).products.find((product) => product.sku === 'PIPA-QA');
  assert.equal(pipe.brand, 'Merek A');
  assert.equal(pipe.item_code, 'PT-A');
  assert.equal(pipe.stock_milli, 0);

  async function photo(name, lines) {
    const encoded = await page.evaluate((lines) => {
      const canvas = document.createElement('canvas');
      canvas.width = 1100;
      canvas.height = 320;
      const ctx = canvas.getContext('2d');
      ctx.fillStyle = '#fff';
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = '#000';
      ctx.font = 'bold 56px Arial';
      lines.forEach((line, index) => ctx.fillText(line, 55, 95 + 85 * index));
      return canvas.toDataURL('image/png').split(',')[1];
    }, lines);
    return file(name, 'image/png', Buffer.from(encoded, 'base64'));
  }

  const menuPhoto = await photo('layanan.png', ['NASI GORENG 25000', 'ROTI BAKAR 18000']);
  await page.getByLabel('Foto daftar menu, produk, atau layanan').setInputFiles(menuPhoto);
  await page.getByText(/Hasil OCR siap diperiksa/).waitFor({ timeout: 60_000 });
  assert.match(await csv.inputValue(), /NASI GORENG.*,25000/);
  await review.click();
  await page.getByText('2 baris siap disimpan.').waitFor();
  await save.click();
  await page.getByText('2 baris tersimpan.', { exact: true }).waitFor();
  assert.ok((await catalog()).products.some((product) => product.name === 'NASI GORENG' && product.price_idr === 25000));

  // The primary file picker must route a price list to editable rows automatically.
  const source = page.getByLabel('Pilih dari perangkat');
  const vision = page.getByRole('checkbox',{name:/Gunakan Agnes AI Vision/}).first();
  await vision.check();
  await page.route('**/api/v1/vision',async route=>{
    const body = route.request().postDataJSON();
    assert.deepEqual(Object.keys(body).sort(),['jpeg','task']);
    assert.equal(body.task,'catalog');
    assert.ok(body.jpeg.startsWith('/9j/'));
    await route.fulfill({json:{menu:false,items:[{name:'Bola basket'}]}});
  });
  await source.setInputFiles(await photo('objek.png',[]));
  await page.getByText('Keluarkan foto').waitFor({timeout:10000});
  assert.equal(await page.locator('.photo-card input').first().inputValue(),'Bola basket');
  await page.getByText('Keluarkan foto').click();
  await page.unroute('**/api/v1/vision');
  await page.route('**/api/v1/vision',route=>route.fulfill({json:{menu:true,items:[
    {name:'Teh S',price:9000},{name:'Teh L',price:null}
  ]}}));
  await source.setInputFiles(await photo('ukuran.png',[]));
  const sizes = page.locator('.menu-item');
  await sizes.nth(1).waitFor({timeout:10000});
  assert.equal(await sizes.first().getByLabel('Harga jual (Rp)').inputValue(),'9000');
  assert.equal(await sizes.nth(1).getByLabel('Harga jual (Rp)').inputValue(),'');
  await sizes.first().getByText('Hapus baris').click();
  await sizes.first().getByText('Hapus baris').click();
  await page.unroute('**/api/v1/vision');
  const fallback = page.waitForResponse(r=>r.url().endsWith('/api/v1/vision'));
  await source.setInputFiles(await photo('jasa.png', ['CUCI MOTOR 15000','CUCI MOBIL 45000']));
  const items = page.locator('.menu-item');
  assert.equal((await fallback).status(),503);
  await items.nth(1).waitFor({timeout:60000});
  await vision.uncheck();
  assert.equal(await items.count(),2);
  assert.equal(await items.first().getByLabel('Harga jual (Rp)').inputValue(),'15000');
  assert.equal(await page.getByRole('button',{name:'Simpan 2 produk'}).isDisabled(),true);
  await items.first().getByLabel('Nama produk').fill('Cuci Motor');
  await items.nth(1).getByLabel('Nama produk').fill('Cuci Mobil');
  await page.getByText('+ Tambah baris',{exact:true}).click();
  await items.nth(2).getByText('Hapus baris').click();
  await page.getByLabel('Saya sudah memeriksa nama, ukuran dan harga.').check();
  await page.getByRole('button',{name:'Simpan 2 produk'}).click();
  await page.getByText('2 produk tersimpan.',{exact:true}).waitFor();
  assert.ok((await catalog()).products.some(p=>p.name==='Cuci Motor' && p.price_idr===15000 && !p.has_photo));
  console.log('Automatic menu, edit, review and save passed');
  await page.getByLabel('Pilih dari perangkat').setInputFiles(await photo('BGN-001.png',['GAGANG PINTU']));
  await page.getByText('Saran dari foto · periksa nama').waitFor({timeout:60000});
  assert.match(await page.locator('.photo-card input').first().inputValue(),/GAGANG PINTU/i);
  await page.getByText('Keluarkan foto').click();
  for (const [id,title] of [['one','ENGSEL PINTU'],['two','KUNCI PAGAR']]) {
    const image=await photo(id+'.png',[title]);
    await page.route('https://www.googleapis.com/drive/v3/files/'+id+'?alt=media',route=>route.fulfill({body:image.buffer,contentType:'image/png'}));
  }
  await page.route('https://www.googleapis.com/drive/v3/about**',route=>route.fulfill({json:{}}));
  await page.route('**/api/v1/public/catalog-drive/config', (route) => route.fulfill({
    json: { client_id: 'qa.apps.googleusercontent.com', api_key: 'browser-key-fixture', project_number: '12345' },
  }));
  await page.route('https://apis.google.com/js/api.js', (route) => route.fulfill({
    contentType: 'application/javascript',
    body: "window.gapi = { load: (_name, options) => options.callback() };",
  }));
  await page.route('https://accounts.google.com/gsi/client', (route) => route.fulfill({
    contentType: 'application/javascript',
    body: `
      class DocsView {
        setIncludeFolders() { return this; }
        setMimeTypes() { return this; }
        setMode() { return this; }
      }
      class PickerBuilder {
        addView() { return this; }
        setDeveloperKey() { return this; }
        setAppId() { return this; }
        setOrigin() { return this; }
        setLocale() { return this; }
        setOAuthToken() { return this; }
        enableFeature() { return this; }
        setMaxItems() { return this; }
        setSelectableMimeTypes() { return this; }
        setCallback(callback) { this.callback = callback; return this; }
        build() { return this; }
        setVisible() { this.callback({ action: 'picked', docs: [
          { id:'one', name:'BGN-007.png', mimeType:'image/png' },
          { id:'two',name:'BGN-008.png', mimeType: 'image/png' },
          { name: 'Dilewati.pdf', mimeType: 'application/pdf' },
        ]}); }
      }
      window.google = {
        accounts: { oauth2: { initTokenClient: ({ scope, callback, include_granted_scopes }) => {
          if (scope !== 'https://www.googleapis.com/auth/drive.file' || include_granted_scopes !== false) {
            throw new Error('Unexpected Drive scope');
          }
          return { requestAccessToken: () => callback({ access_token: 'browser-only-fixture' }) };
        }}},
        picker: { DocsView, PickerBuilder, ViewId: { DOCS: 'docs' }, DocsViewMode: { LIST: 'list' },
          Feature: { MULTISELECT_ENABLED: 'multiple' }, Action: { PICKED: 'picked', CANCEL: 'cancel' } },
      };
    `,
  }));
  await page.getByRole('button', { name: 'Siapkan Google Drive' }).click();
  await page.getByRole('button', { name: 'Pilih foto di Google Drive' }).click();
  await page.getByText(/Periksa nama setiap produk/).waitFor({timeout:90000});
  const cards=page.locator('.photo-card');
  const previews = new Map();
  await page.getByText(/Pilihan lain · Impor CSV/).click();
  assert.equal(await csv.isVisible(), false);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  assert.equal(await cards.count(),2);
  for (const [index,title] of ['Engsel Pintu','Kunci Pagar'].entries()) {
    const card=cards.nth(index);
    const input=card.getByLabel('Nama produk');
    assert.equal((await input.inputValue()).toUpperCase(),title.toUpperCase());
    previews.set(title, await card.locator('img').getAttribute('src'));
    await input.fill(title);
    await card.getByLabel('Harga jual (Rp)').fill('25.000');
  }
  await proof('impor', page.locator('.photo-grid'));
  await page.getByRole('button',{name:'Simpan 2 produk'}).click();
  await page.getByText('2 produk dan foto tersimpan.').waitFor();
  const importedDriveItems = (await catalog()).products.filter(item => ['Kunci Pagar', 'Engsel Pintu'].includes(item.name));
  assert.equal(importedDriveItems.length, 2);
  assert.ok(importedDriveItems.every(item => item.has_photo && item.price_idr === 25000));

  assert.equal(new Set(previews.values()).size, 2);
  await page.getByText('Impor katalog, menu, atau layanan', { exact: true }).click();
  await page.locator('.phone-add').click();
  const create = page.getByTestId('btn-create-product');
  await page.getByTestId('input-prod-name').fill('Palu Besi');
  await page.getByTestId('input-prod-price').fill('32000');
  await page.getByTestId('input-prod-cost').fill('15000');
  await page.getByTestId('input-prod-stock').fill('5');
  assert.equal(await create.isDisabled(), true);
  const upload = page.locator('.photo-entry input[type=file]');
  await upload.setInputFiles(menuPhoto);
  const preview = page.getByAltText('Pratinjau produk', {exact:true});
  await preview.waitFor();
  const before = await preview.getAttribute('src');
  await upload.setInputFiles(await photo('palu.png', ['PALU BESI']));
  await page.waitForFunction(old => {
    const img = document.querySelector('.photo-entry img');
    return img?.naturalWidth > 0 && img.src !== old;
  }, before);
  previews.set('Palu Besi', await preview.getAttribute('src'));
  await proof('manual', page.locator('form:has(.photo-entry)'));
  await create.click();
  await page.locator('tbody tr:has(.product-actions)').filter({hasText:'Palu Besi'}).waitFor();
  await page.reload();
  await page.locator('.desk-toggle').click();
  await page.getByTestId('tab-catalog').click();
  await page.getByRole('button', {name:'Buku menu',exact:true}).click();
  for (const [title,src] of previews) {
    const img=page.locator('dialog article').filter({hasText:title}).locator('img');
    await img.waitFor();
    assert.equal(await img.evaluate(el=>getComputedStyle(el).objectFit),'contain');
    assert.ok((await img.getAttribute('src')) === src, 'Saved photo mismatch for '+title);
  }
  await proof('menu', page.locator('dialog[open]'));
  await page.locator('dialog').getByText('Tutup',{exact:true}).click();
  console.log('Photo upload, mandatory manual photo, replacement and menu reload passed');
  await page.locator('.desk-toggle').click();
  await page.locator('.nav-more > summary').click();
  await page.getByTestId('tab-stocktake').click();
  await page.getByText('Foto barang masuk tanpa nota',{exact:true}).click();
  const labelPhoto = await photo('barang.png',['PIPA PVC B','JUMLAH 3']);
  await page.getByLabel('Foto label barang').setInputFiles(labelPhoto);
  await page.getByText('Periksa barang dan jumlah yang datang.',{exact:true}).waitFor();
  const other=(await catalog()).products.find(p=>p.sku==='PIPA-B');
  assert.equal(other.stock_milli,0);
  assert.equal(await page.getByRole('combobox',{name:'Barang diterima'}).inputValue(),other.id);
  assert.equal(await page.getByLabel('Jumlah masuk',{exact:true}).inputValue(),'3');
  await page.getByText('Konfirmasi tambah stok',{exact:true}).click();
  await page.getByText(/Stok Pipa PVC B sekarang 3 sak/).waitFor();
  assert.equal((await catalog()).products.find(p=>p.id===other.id).stock_milli,3000);
  await page.getByText(/Barang baru datang/).click();
  await page.getByTestId('purchase-supplier').selectOption(supplier.id);
  await page.getByText('Hubungkan kode barang pemasok', { exact: true }).click();
  await page.getByLabel('Kode dari pemasok', { exact: true }).fill('PIPATEST');
  await page.locator('#supplier-code-product').selectOption(pipe.id);
  await page.getByRole('button', { name: 'Simpan padanan kode' }).click();
  await page.getByText('Padanan kode pemasok tersimpan.').waitFor();
  await page.getByText('Foto nota kulakan', { exact: true }).waitFor();
  const byName = await photo('nama.png',['PIPA PVC 2 x 35000 70000']);
  await page.getByLabel('Foto nota', { exact: true }).setInputFiles(byName);
  await page.getByText('Kode pada nota PIPA PVC',{exact:true}).waitFor();
  assert.equal(await page.getByTestId('purchase-product').inputValue(), pipe.id);
  const invoice = await photo('nota.png', ['PIPATEST PIPA PVC 2 x 35000 70000']);
  await page.getByLabel('Foto nota', { exact: true }).setInputFiles(invoice);
  await page.getByText(/Kode pada nota PIPATEST/).waitFor();
  await page.getByText(/0 baris perlu dipilih produknya/).waitFor({ timeout: 60_000 });
  assert.equal(await page.getByTestId('purchase-product').inputValue(), pipe.id);
  assert.equal(await page.getByLabel('Kuantitas', { exact: true }).inputValue(), '2');
  assert.equal((await catalog()).products.find((product) => product.id === pipe.id).stock_milli, 0);
  await page.getByLabel('Nomor nota pemasok').fill('NOTA-BROWSER-12');
  await page.getByLabel('Jatuh tempo pembayaran pemasok').fill(date);
  await page.getByRole('button', { name: 'Konfirmasi nota dan terima stok' }).click();
  await page.getByTestId('purchase-status').filter({ hasText: /^Barang diterima$/ }).waitFor();
  await page.getByText(date, { exact: true }).waitFor();
  assert.equal((await catalog()).products.find((product) => product.id === pipe.id).stock_milli, 2000);
  await page.getByRole('checkbox', { name: 'Jatuh tempo pemasok' }).check();
  await page.getByRole('button', { name: /Jatuh tempo 2026-12-29/ }).waitFor();

  await page.locator('.desk-toggle').click();
  await page.getByTestId('tab-customers').click();
  await page.getByLabel('Nama pelanggan', { exact: true }).fill('Pelanggan Toko');
  await page.getByLabel('Telepon', { exact: true }).fill('0812345678');
  await page.getByLabel(/Kode anggota/).fill('MEM-001');
  await page.getByRole('button', { name: 'Simpan pelanggan' }).click();
  await page.getByText('Anggota MEM-001', { exact: true }).waitFor();
  await page.getByLabel('Hasil komunikasi').fill('Minta kabar stok baru');
  await page.getByLabel('Hubungi lagi').fill(date);
  await page.getByText('Catat kontak',{exact:true}).click();
  await page.getByText(/Perlu dihubungi · 1 jadwal/).click();
  await page.getByRole('button',{name:/Minta kabar stok baru/}).click();
  await page.getByText('Riwayat kontak',{exact:true}).click();
  await page.locator('p').filter({hasText:'Minta kabar stok baru'}).waitFor();
  await page.getByLabel('Referensi tagihan', { exact: true }).fill('TAGIHAN-01');
  await page.getByLabel('Nominal tagihan (Rp)', { exact: true }).fill('175000');
  await page.getByLabel('Jatuh tempo pelanggan', { exact: true }).fill(date);
  await page.getByRole('button', { name: 'Simpan tagihan' }).click();
  await page.getByText('TAGIHAN-01', { exact: true }).waitFor();
  page.once('dialog', (dialog) => dialog.accept());
  await page.getByRole('button', { name: 'Tandai lunas' }).click();
  await page.getByText('Belum ada tagihan dalam daftar ini.').waitFor();
  await page.getByRole('checkbox', { name: 'Lihat tagihan lunas' }).check();
  await page.getByText('TAGIHAN-01', { exact: true }).waitFor();
  await page.getByText('Lunas', { exact: true }).waitFor();
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
  assert.deepEqual(failures, []);
} finally {
  await browser.close();
}
console.log('Chrome 390px passed catalog CSV, actual image OCR, filenames, mock Google Picker, receipt review and stock, customer membership and due settlement.');
