let explorerVersion = 0;
function resetExplorer() {
  explorerVersion++;
  byId('explorer-results').replaceChildren();
  byId('explorer-summary').replaceChildren();
  const raw = byId('explorer-json');
  raw.textContent = '';
  raw.parentElement.hidden = true;
  raw.parentElement.open = false;
}
byId('exp-merchant-id').oninput = byId('exp-purpose').oninput = resetExplorer;
document.getElementById('btn-explore-tx').addEventListener('click', async () => {
  try {
    resetExplorer();
    const version = explorerVersion;
    const mid = encodeURIComponent(document.getElementById('exp-merchant-id').value.trim());
    const purp = encodeURIComponent(document.getElementById('exp-purpose').value.trim());
    async function page(after = '') {
      const res = await api('GET', `/api/v1/platform/transactions?merchant_id=${mid}&purpose=${purp}&limit=50` + (after ? '&after='+encodeURIComponent(after) : ''));
      if (version !== explorerVersion) return;
      const el = document.getElementById('explorer-json');
      el.textContent = JSON.stringify(res, null, 2);
      el.classList.remove('hidden');
      el.parentElement.hidden = false;
      const results = byId('explorer-results');
      results.querySelector('[data-more]')?.remove();
      byId('explorer-summary').replaceChildren();
      if (!res.transactions.length) results.textContent = 'Belum ada transaksi yang sesuai.';
      for (const transaction of res.transactions) {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'rounded border px-2 py-1';
        button.textContent = transaction.receipt_number + ' · Rp ' + formatNumber(transaction.grand_total_idr) + ' · ' + shortDate(transaction.accepted_at);
        button.addEventListener('click', async () => {
          try {
            const detail = await api('GET', '/api/v1/platform/transactions/' + encodeURIComponent(transaction.id) + '?merchant_id=' + mid + '&purpose=' + purp);
            if (version !== explorerVersion) return;
            el.textContent = JSON.stringify(detail, null, 2);
            const tx = detail.transaction;
            byId('explorer-summary').replaceChildren(
              node('h2','Struk ' + tx.receipt_number,''),
              node('p',tx.payment_method + ' · ' + tx.status + ' · ' + tx.cashier_email_masked,''),
              node('p','Subtotal Rp '+formatNumber(tx.subtotal_idr)+' · Diskon Rp '+formatNumber(tx.discount_idr)+' · Pajak Rp '+formatNumber(tx.tax_idr),''),
              node('strong','Total Rp '+formatNumber(tx.grand_total_idr),'')
            );
          } catch (err) { alert(err.message); }
        });
        results.append(button);
      }
      if (res.next_cursor) {
        const more = node('button','Muat transaksi berikutnya','rounded border px-2 py-1');
        more.dataset.more = 'true';
        more.onclick = async () => {
          more.disabled = true;
          try { await page(res.next_cursor); }
          catch (error) { more.disabled = false; alert(error.message); }
        };
        results.append(more);
      }
    }
    await page();
  } catch (err) { alert(err.message); }
});
document.getElementById('btn-load-trends').addEventListener('click', async () => {
  try {
    const res = await api('GET', '/api/v1/platform/intelligence/trends');
    const summary = byId('trends-summary');
    summary.replaceChildren(node('p',res.total_eligible_opted_in_merchants + ' klien ikut serta. Setiap kategori perlu minimal ' + res.min_cohort_threshold + ' klien untuk tampil.',''));
    for (const category of res.categories) {
      summary.append(node('div',category.standard_category + ' · ' + (category.suppressed ? 'Data belum cukup' : 'Rp '+formatNumber(category.total_revenue_idr)),'client-row'));
    }
    const el = document.getElementById('trends-json');
    el.textContent = JSON.stringify(res, null, 2);
    el.classList.remove('hidden');
    el.parentElement.hidden = false;
  } catch (err) { alert(err.message); }
});
