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

  // Keep the OCR line coordinates so adjacent menu columns never share a price list.
  function menuRows(tsv, width) {
    const lines = new Map();
    for (const row of tsv.split('\n')) {
      const c = row.split('\t');
      if (c[0] !== '5' || !c[11]?.trim()) continue;
      const key = c.slice(1,5).join('/');
      if (!lines.has(key)) lines.set(key, []);
      lines.get(key).push({text:c[11].trim(),x:+c[6],w:+c[8],y:+c[7],h:+c[9],confidence:+c[10]});
    }
    function amount(raw) {
      const m = raw.replace(/^rp\.?/i,'').replace(/,-$/,'').match(/^(\d{1,3}(?:[.,]\d{3})+|\d{1,9}(?:[.,]\d{1,2})?)(rb|k|ribu)?$/i);
      if (!m) return null;
      const n = Number(m[1].replace(/[.,](?=\d{3}(?:[.,]|$))/g,'').replace(',','.'));
      if (!n) return null;
      return {price:n*(m[2] || n<1000 ? 1000 : 1),short:!m[2] && n<1000};
    }
    const entries=[],headers=[];
    for (const words of lines.values()) {
      let label=[],prices=[];
      function flush(){
        const name=label.map(w=>w.text).join(' ').replace(/\s+(?:lihat|menu|nya+|[A-Z]@?)$/i,'').replace(/^[\d]+[.)]\s+|^[^\p{L}\d]+|[.·…:\s–-]+$/gu,'').trim();
        if (!/^\d+[”"’]/.test(name) && (name.match(/\p{L}/gu)||[]).length>=3 && name.length<=100 && !/^(diskon|total|subtotal|pajak|telp|promo|harga|discount|cashback|whatsapp)\b/i.test(name) && prices.length && prices.length<=6) {
          entries.push({name,prices,x:label[0].x,y:label[0].y,h:label[0].h});
        }
        label=[];prices=[];
      }
      for (const word of words) {
        const t=word.text;
        if (/^(rp\.?|[.·…:–-]+)$/i.test(t)) continue;
        if (/^(rb|ribu|k)$/i.test(t) && prices.length) continue;
        if (/^(?:RLI?J?|SML|ML|S|M|L|XL|XXL|R|J|small|medium|large|regular|jumbo|hot|iced?)$/i.test(t) && !prices.length) {
          headers.push(word);
        }
        const a=amount(t);
        if (a && label.length) {
          if (t.length===1 && word.confidence<45 && !prices.length) continue;
          prices.push({...a,...word});
        } else {
          if (prices.length) flush();
          if (/^[^\p{L}\d]+$/u.test(t) || (!label.length && /^\d+[.)]?$/.test(t))) continue;
          label.push(word);
        }
      }
      flush();
    }
    const rows=[];
    for (const e of entries) {
      const peers=entries.filter(o=>Math.abs(o.x-e.x)<width*.09);
      if (peers.length<2 || !peers.some(o=>o!==e && Math.abs(o.prices[0].x-e.prices[0].x)<width*.22)) continue;
      if (peers.some(o=>o!==e && o.y<=e.y && Math.abs(o.y-e.y)<e.h &&
          o.name.length>e.name.length && o.name.startsWith(e.name))) continue;
      const near=headers.filter(h=>h.y<e.y && h.x>=e.prices[0].x-width*.055 && h.x<=e.prices.at(-1).x+width*.055);
      const last=Math.max(...near.map(h=>h.y));
      let sizes=near.filter(h=>last-h.y<Math.max(h.h,5)).map(h=>h.text.toUpperCase());
      if (sizes.length===1 && /^(RLI?J?|SML|ML)$/.test(sizes[0])) sizes=sizes[0].replace('I','').split('');
      if (sizes.join('')==='RL' && e.prices.length===3 && headers.some(h=>/^RLI?J$/i.test(h.text))) sizes.push('J');
      const invalidOrder=e.prices.some((p,i)=>i>0 && (p.price<e.prices[i-1].price ||
          p.price>4*e.prices[i-1].price));
      e.prices.forEach((p,i)=>{
        const variant=e.prices.length===1?'':((sizes.length===e.prices.length?sizes[i]:'Varian '+(i+1))+' · ');
        const uncertain=p.confidence<35 || invalidOrder || !Number.isSafeInteger(p.price);
        rows.push({name:variant+e.name,price:uncertain?'':String(p.price),raw:p.text,short:p.short});
      });
    }
    return new Set(rows.map(r=>r.name.split(' · ').at(-1))).size>=2?rows:[];
  }
  window.readPosCatalog = file => read(file,true,true);
  window.readPosProductLabel = file => read(file, true);
  window.readPosImage = file => read(file, false);
  async function read(file, product, catalog=false) {
    if (!file || file.size > 16000000 || !['image/jpeg','image/png','image/webp'].includes(file.type)) {
      throw new Error('Pilih foto JPG, PNG, atau WebP hingga 16 MB.');
    }
    const bitmap = await createImageBitmap(file);
    let canvas, page;
    try {
      if (catalog) {
        const k=Math.min(4,2100/Math.max(bitmap.width,bitmap.height));
        page=document.createElement('canvas');
        page.width=Math.max(1,Math.round(bitmap.width*k));
        page.height=Math.max(1,Math.round(bitmap.height*k));
        const context=page.getContext('2d');
        context.fillStyle='white';
        context.fillRect(0,0,page.width,page.height);
        context.filter='grayscale(1) contrast(160%)';
        context.drawImage(bitmap,0,0,page.width,page.height);
      }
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
      if (page) {
        await worker.setParameters({tessedit_pageseg_mode:tesseract.PSM.SINGLE_BLOCK});
        const {data}=await worker.recognize(page,{}, {tsv:true});
        const rows=menuRows(data.tsv,page.width);
        if (rows.length) return JSON.stringify({rows});
      }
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
        const label=candidates.filter(c=>c.height>=tallest*0.85)
          .sort((a,b)=>b.text.length-a.text.length)[0].text;
        return catalog?JSON.stringify({label}):label;
      }
      const result = await worker.recognize(image);
      return result.data.text;
    } finally {
      await worker.terminate();
    }
  };
})();
