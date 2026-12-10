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
  window.readPosImage = async (file) => {
    if (!file || file.size > 12 * 1024 * 1024 || !['image/jpeg','image/png','image/webp'].includes(file.type)) {
      throw new Error('Pilih foto JPG, PNG, atau WebP hingga 12 MB.');
    }
    const bitmap = await createImageBitmap(file);
    let canvas;
    try {
      const scale = Math.min(1, 2200 / Math.max(bitmap.width, bitmap.height));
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
      const result = await worker.recognize(image);
      return result.data.text;
    } finally {
      await worker.terminate();
    }
  };
})();
