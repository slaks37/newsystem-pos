(() => {
  const form = document.getElementById('planning-tool');
  const status = document.getElementById('planning-status');
  const result = document.getElementById('planning-results');
  const integer = new Intl.NumberFormat('id-ID', { maximumFractionDigits: 0 });
  const rupiah = new Intl.NumberFormat('id-ID', {
    maximumFractionDigits: 0, style: 'currency', currency: 'IDR',
  });
  const percentageOfMonth = new Intl.NumberFormat('id-ID', { maximumFractionDigits: 2 });
  function renderValue(value, unit) {
    if (value === null) return 'Tidak terhitung dengan asumsi ini';
    if (!Number.isSafeInteger(value)) throw new Error('Hasil simulasi tidak valid.');
    if (unit === 'idr') return rupiah.format(value);
    if (unit === 'month') return integer.format(value) + ' bulan';
    if (unit === 'decimal-month') return percentageOfMonth.format(value / 100) + ' bulan';
    return integer.format(value);
  }

  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    const button = form.querySelector('button[type="submit"]');
    const payload = Object.fromEntries(
      [...new FormData(form)].map(([key, value]) => [key, Number(value)]),
    );
    button.disabled = true;
    status.textContent = 'Menghitung simulasi…';
    result.hidden = true;
    try {
      const response = await fetch('/api/v1/public/tools/' + form.dataset.endpoint, {
        method: 'POST',
        headers: {'Content-Type': 'application/json'},
        body: JSON.stringify(payload),
        credentials: 'same-origin',
        signal: AbortSignal.timeout(12_000),
      });
      const contentType = response.headers.get('Content-Type') ?? '';
      const data = contentType.includes('application/json') ? await response.json() : null;
      if (!response.ok || !data) throw new Error(data?.message || 'Perhitungan belum tersedia.');
      for (const field of result.querySelectorAll('[data-result]')) {
        field.textContent = renderValue(data[field.dataset.result], field.dataset.unit);
      }
      result.hidden = false;
      status.textContent = 'Simulasi selesai.';
    } catch (error) {
      status.textContent = error.name === 'TimeoutError' ?
        'Koneksi terlalu lama. Coba hitung kembali.' :
        error instanceof TypeError ? 'Periksa koneksi dan coba lagi.' : error.message;
    } finally {
      button.disabled = false;
    }
  });
  form.hidden = false;
})();
