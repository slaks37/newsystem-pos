async function loadPlatform(session, access) {
  const requests = [];
  if (access.overview) {
    requests.push(api('GET', '/api/v1/platform/overview').then((data) => {
      byId('overview-json').textContent = JSON.stringify(data, null, 2);
    }));
  }
  if (access.score_rules) requests.push(loadScoreRules(session.role));
  await Promise.all(requests);
}
document.getElementById('btn-explore-tx').addEventListener('click', async () => {
  try {
    const mid = encodeURIComponent(document.getElementById('exp-merchant-id').value.trim());
    const purp = encodeURIComponent(document.getElementById('exp-purpose').value.trim());
    const res = await api('GET', `/api/v1/platform/transactions?merchant_id=${mid}&purpose=${purp}`);
    const el = document.getElementById('explorer-json');
    el.textContent = JSON.stringify(res, null, 2);
    el.classList.remove('hidden');
    const results = byId('explorer-results');
    results.replaceChildren();
    for (const transaction of res.transactions) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'rounded border px-2 py-1';
      button.textContent = 'Lihat struk ' + transaction.receipt_number;
      button.addEventListener('click', async () => {
        try {
          const detail = await api('GET', '/api/v1/platform/transactions/' + encodeURIComponent(transaction.id) + '?merchant_id=' + mid + '&purpose=' + purp);
          el.textContent = JSON.stringify(detail, null, 2);
        } catch (err) { alert(err.message); }
      });
      results.append(button);
    }
  } catch (err) { alert(err.message); }
});
document.getElementById('btn-load-trends').addEventListener('click', async () => {
  try {
    const res = await api('GET', '/api/v1/platform/intelligence/trends');
    const el = document.getElementById('trends-json');
    el.textContent = JSON.stringify(res, null, 2);
    el.classList.remove('hidden');
  } catch (err) { alert(err.message); }
});
