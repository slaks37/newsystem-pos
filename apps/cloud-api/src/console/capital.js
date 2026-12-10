const capitalBase = '/api/v1/platform/partnership/applications';
const labels = {
  submitted: 'Diajukan', screening: 'Penelaahan awal', needs_info: 'Perlu informasi tambahan',
  interview: 'Wawancara', due_diligence: 'Penelaahan lanjutan', recommended: 'Rekomendasi peninjau',
  declined: 'Belum dilanjutkan', withdrawn: 'Ditarik', closed: 'Selesai ditelaah',
  mentoring: 'Pendampingan usaha', commercial_collaboration: 'Kolaborasi bisnis',
  growth_review: 'Diskusi kesiapan pengembangan',
};
const reviewActions = {
  submitted: [['screen', 'Mulai penelaahan']],
  screening: [['needs_info', 'Minta informasi tambahan'], ['interview', 'Lanjut ke wawancara'],
    ['due_diligence', 'Mulai penelaahan lanjutan'], ['decline', 'Akhiri penelaahan']],
  interview: [['needs_info', 'Minta informasi tambahan'], ['due_diligence', 'Mulai penelaahan lanjutan'],
    ['decline', 'Akhiri penelaahan']],
  due_diligence: [['needs_info', 'Minta informasi tambahan'], ['recommend', 'Ajukan rekomendasi'],
    ['decline', 'Akhiri penelaahan']],
  recommended: [['decline', 'Akhiri penelaahan']],
};
const dateTimeWib = new Intl.DateTimeFormat('id-ID', {
  dateStyle: 'medium', timeStyle: 'short', timeZone: 'Asia/Jakarta',
});
const idr = new Intl.NumberFormat('id-ID', {style: 'currency', currency: 'IDR', maximumFractionDigits: 0});
let capitalSession;
let reviewerOptions = [];
let currentCase;
let nextCases;

function capitalNode(tag, text, className = '') {
  const node = document.createElement(tag);
  node.textContent = text;
  node.className = className;
  return node;
}

function option(value, label) {
  const element = capitalNode('option', label);
  element.value = value;
  return element;
}

async function withCapitalControls(action) {
  const controls = byId('capital-controls');
  if (controls.disabled) return;
  controls.disabled = true;
  byId('capital-status').textContent = '';
  try {
    await action();
  } catch (err) {
    byId('capital-status').textContent = err.message;
  } finally {
    controls.disabled = false;
  }
}

async function loadCases(before) {
  const data = await api('GET', capitalBase + (before ? '?before=' + encodeURIComponent(before) : ''));
  nextCases = data.next_before;
  byId('capital-next').hidden = !nextCases;
  byId('capital-intake').textContent = data.intake_enabled ? '' : 'Penerimaan pengajuan baru sedang ditutup.';
  const list = byId('capital-cases');
  if (!before) list.replaceChildren();
  for (const item of data.applications) {
    const row = capitalNode('li', '');
    const button = capitalNode('button', item.title, 'w-full break-words text-left font-semibold text-teal-800 underline');
    button.type = 'button';
    button.addEventListener('click', () => withCapitalControls(() => loadCase(item.id)));
    row.append(button, capitalNode('p', item.merchant_name + ' · ' + labels[item.status], 'break-words text-xs text-slate-600'));
    list.append(row);
  }
  if (!list.children.length) list.append(capitalNode('li', 'Belum ada pengajuan.', 'text-sm text-slate-600'));
}

function casePath(id) {
  return capitalBase + '/' + encodeURIComponent(id);
}

function clearCase() {
  currentCase = null;
  byId('capital-detail').hidden = true;
  byId('capital-placeholder').hidden = false;
  byId('capital-evidence-result').replaceChildren();
}

async function loadCase(id) {
  clearCase();
  const data = await api('GET', casePath(id));
  const item = data.application;
  currentCase = item;
  byId('capital-title').textContent = item.title;
  byId('capital-byline').textContent = [item.merchant_name, labels[item.aim], labels[item.status]].join(' · ');
  byId('capital-goals').textContent = item.goals;
  byId('capital-reviewer').textContent = item.reviewer_name ? 'Peninjau · ' + item.reviewer_name : 'Belum ada peninjau yang ditugaskan.';
  const open = !['declined', 'withdrawn', 'closed'].includes(item.status);
  const coordinator = capitalSession.role === 'platform_owner';
  const assigned = item.reviewer_id === capitalSession.platform_user_id;
  byId('capital-assign').hidden = !coordinator || !open || item.status === 'recommended';
  const reviewers = byId('capital-reviewer-select');
  reviewers.replaceChildren(option('', reviewerOptions.length ? 'Pilih peninjau aktif' : 'Belum ada peninjau dengan autentikator aktif'),
    ...reviewerOptions.map(user => option(user.id, user.name)));
  reviewers.value = reviewerOptions.some(user => user.id === item.reviewer_id) ? item.reviewer_id : '';

  const actions = coordinator && item.status === 'recommended'
    ? [['close', 'Tutup setelah penelaahan']]
    : assigned ? reviewActions[item.status] || [] : [];
  byId('capital-review').reset();
  byId('capital-action').replaceChildren(option('', 'Pilih tindakan'), ...actions.map(([value, label]) => option(value, label)));
  byId('capital-review').hidden = actions.length === 0;
  byId('capital-evidence').hidden = !open || !assigned;

  const timeline = byId('capital-timeline');
  timeline.replaceChildren();
  for (const entry of data.timeline) {
    const row = capitalNode('li', '', 'border-l-2 border-teal-500 pl-3');
    row.append(capitalNode('p', labels[entry.status] + ' · ' + dateTimeWib.format(new Date(entry.created_at)) + ' WIB', 'font-semibold'));
    if (entry.public_message) row.append(capitalNode('p', entry.public_message, 'whitespace-pre-wrap break-words'));
    if (entry.internal_note) row.append(capitalNode('p', 'Catatan tim · ' + entry.internal_note, 'whitespace-pre-wrap break-words text-slate-600'));
    timeline.append(row);
  }
  byId('capital-detail').hidden = false;
  byId('capital-placeholder').hidden = true;
}

async function saveCase(action, fields) {
  const {id, revision} = currentCase;
  await api('POST', casePath(id) + '/' + action, {revision, ...fields});
  await loadCase(id);
  await loadCases();
  byId('capital-status').textContent = 'Perubahan pengajuan disimpan.';
}

async function showEvidence(scope) {
  const container = byId('capital-evidence-result');
  container.replaceChildren();
  const response = await api('POST', casePath(currentCase.id) + '/evidence', {scope});
  const summary = response.summary;
  if (!summary) {
    container.textContent = response.message;
    return;
  }
  const formatMoney = value => value == null ? 'Data belum cukup' : idr.format(value);
  const entries = [['Periode', summary.period_start + ' – ' + summary.period_end]];
  if (scope === 'growth_summary') {
    entries.push(['Growth Score', summary.score == null ? 'Data belum cukup' : summary.score + ' / 100'],
      ['Cakupan', summary.coverage_pct + '%'], ['Versi metode', summary.rule_version]);
  } else {
    entries.push(['Penjualan bersih', formatMoney(summary.net_sales_idr)],
      ['Harga pokok', formatMoney(summary.hpp_idr)], ['Biaya operasional', formatMoney(summary.operating_expenses_idr)],
      ['Transaksi terkonfirmasi', summary.confirmed_sales], ['Transaksi dengan HPP', summary.sales_with_hpp]);
  }
  const list = capitalNode('dl', '', 'grid grid-cols-2 gap-2 rounded border border-slate-200 p-3');
  for (const [term, value] of entries) list.append(capitalNode('dt', term), capitalNode('dd', value, 'font-semibold'));
  container.append(list);
}

bindPlatformLogin('capital', async (session) => {
  capitalSession = session;
  clearCase();
  reviewerOptions = session.role === 'platform_owner'
    ? (await api('GET', '/api/v1/platform/partnership/reviewers')).reviewers : [];
  await loadCases();
  byId('capital-name').textContent = session.name;
});
byId('capital-refresh').addEventListener('click', () => withCapitalControls(async () => {
  clearCase();
  await loadCases();
}));
byId('capital-next').addEventListener('click', () => withCapitalControls(() => loadCases(nextCases)));
byId('capital-assign').addEventListener('submit', event => {
  event.preventDefault();
  withCapitalControls(() => saveCase('assign', {reviewer_id: byId('capital-reviewer-select').value}));
});
byId('capital-review').addEventListener('submit', event => {
  event.preventDefault();
  withCapitalControls(() => saveCase('review', {
    action: byId('capital-action').value,
    public_message: byId('capital-message').value,
    internal_note: byId('capital-note').value,
  }));
});
byId('capital-growth').addEventListener('click', () => withCapitalControls(() => showEvidence('growth_summary')));
byId('capital-financial').addEventListener('click', () => withCapitalControls(() => showEvidence('financial_summary')));
