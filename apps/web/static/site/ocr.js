(() => {
  let library;
  function loadLibrary() {
    if (!library) {
      library = new Promise((resolve, reject) => {
        const script = document.createElement('script');
        script.src = '/site/ocr/tesseract.min.js';
        script.onload = () => resolve(window.Tesseract);
        script.onerror = () => {
          library = undefined;
          script.remove();
          reject(new Error('Mesin OCR gagal dimuat.'));
        };
        document.head.append(script);
      });
    }
    return library;
  }
  // Product packaging often has several separate text regions on a busy background.
  // Prefer large, adjacent lines over fine print. Keep full-page OCR for receipts.
  async function labelLines(worker, image) {
    const {data} = await worker.recognize(image, {}, {tsv:true});
    const lines = new Map();
    for (const row of (data.tsv || '').split('\n')) {
      const cells = row.split('\t');
      if (cells[0] !== '5' || Number(cells[10]) < 42) continue;
      const word = cells[11]?.trim();
      if (!word || !/[a-z0-9]/i.test(word)) continue;
      const key = cells.slice(1,5).join('/');
      const [x,y,w,h] = cells.slice(6,10).map(Number);
      const line = lines.get(key) || {words:[],x,y,h:0,right:0};
      line.words.push(word);
      line.h = Math.max(line.h, h);
      line.right = Math.max(line.right, x+w);
      lines.set(key, line);
    }
    const labels = [...lines.values()].filter(l=>l.words.join('').replace(/[^a-z]/gi,'').length>=3);
    const main = labels.sort((a,b)=>b.h-a.h)[0];
    if (!main) return {text:'',height:0};
    const text = labels.filter(l=>l.h>=main.h*0.68 && Math.abs(l.y-main.y)<main.h*2.8 &&
      l.x<main.right && l.right>main.x).sort((a,b)=>a.y-b.y).slice(0,3)
      .map(l=>l.words.join(' ')).join(' ');
    return {text, height:main.h};
  }

  window.readPosProductLabel = file => read(file, true);
  window.readPosImage = file => read(file, false);
  async function read(file, product) {
    if (!file || file.size > 16000000 || !['image/jpeg','image/png','image/webp'].includes(file.type)) {
      throw new Error('Pilih foto JPG, PNG, atau WebP hingga 16 MB.');
    }
    const bitmap = await createImageBitmap(file);
    let canvas;
    try {
      const scale = Math.min(product ? 2 : 1, (product ? 1600 : 2200) / Math.max(bitmap.width, bitmap.height));
      canvas = document.createElement('canvas');
      canvas.width = Math.max(1, Math.round(bitmap.width * scale));
      canvas.height = Math.max(1, Math.round(bitmap.height * scale));
      canvas.getContext('2d', { alpha: false }).drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    } finally {
      bitmap.close();
    }
    const image = await new Promise((resolve) => canvas.toBlob(resolve, 'image/png'));
    if (!image) throw new Error('Foto tidak dapat dibaca.');
    const tesseract = await loadLibrary();
    const root = location.origin + '/site/ocr/';
    const worker = await tesseract.createWorker('ind', 1, {
      workerPath: root + 'worker.min.js',
      corePath: root + 'tesseract-core-lstm.wasm.js',
      langPath: root.slice(0, -1),
      workerBlobURL: false,
    });
    try {
      if (product) {
        await worker.setParameters({tessedit_pageseg_mode:tesseract.PSM.SPARSE_TEXT});
        const direct = await labelLines(worker, image);
        // Compare both polarities even when small print already contains multiple words.
        const ctx = canvas.getContext('2d');
        const pixels = ctx.getImageData(0,0,canvas.width,canvas.height);
        const rgba = pixels.data;
        for (let i=0;i<rgba.length;i+=4) {
          const dark = (rgba[i]*3+rgba[i+1]*6+rgba[i+2]) < 1000;
          rgba[i]=rgba[i+1]=rgba[i+2]=dark ? 0 : 255;
        }
        ctx.putImageData(pixels,0,0);
        const highContrast = await labelLines(worker, canvas);

        // White lettering on a dark package needs the opposite polarity.
        // Remove the connected light backdrop before inverting the lettering.
        const w = canvas.width, h = canvas.height;
        const stack = new Uint32Array(w*h);
        let end = 0;
        function visit(i) {
          if (rgba[4*i]) {
            rgba[4*i]=0;
            stack[end++]=i;
          }
        }
        for (let x=0;x<w;x++) {visit(x);visit((h-1)*w+x);}
        for (let y=0;y<h;y++) {visit(y*w);visit(y*w+w-1);}
        while (end) {
          const i=stack[--end];
          if (i%w) visit(i-1);
          if (i%w<w-1) visit(i+1);
          if (i>=w) visit(i-w);
          if (i+w<w*h) visit(i+w);
        }
        for (let i=0;i<rgba.length;i+=4) rgba[i]=rgba[i+1]=rgba[i+2]=255-rgba[i];
        ctx.putImageData(pixels,0,0);
        const inverted = await labelLines(worker, canvas);
        const candidates = [direct, highContrast, inverted];
        const tallest = Math.max(...candidates.map(c=>c.height));
        return candidates.filter(c=>c.height>=tallest*0.85)
          .sort((a,b)=>b.text.length-a.text.length)[0].text;
      }
      const result = await worker.recognize(image);
      return result.data.text;
    } finally {
      await worker.terminate();
    }
  };
})();
