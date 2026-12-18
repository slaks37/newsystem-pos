export async function attachProductPhoto(page) {
  const data = await page.evaluate(() => {
    const canvas = document.createElement('canvas');
    canvas.width = 320;
    canvas.height = 200;
    const ctx = canvas.getContext('2d');
    ctx.fillStyle = 'white';
    ctx.fillRect(0, 0, 320, 200);
    ctx.fillStyle = 'black';
    ctx.font = 'bold 26px Arial';
    ctx.fillText('Produk uji', 35, 90);
    return canvas.toDataURL().split(',')[1];
  });
  await page.locator('.photo-entry input[type=file]').setInputFiles({
    name: 'produk.png', mimeType: 'image/png', buffer: Buffer.from(data, 'base64'),
  });
  await page.getByAltText('Pratinjau produk', {exact:true}).waitFor();
}
