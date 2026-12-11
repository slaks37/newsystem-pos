let homepageItem;
let homepageCopy;
let homepageRole;
let homepageDirty = false;
let previewHtml = null;

const homepageCanEdit = () =>
  ['platform_owner', 'marketing_admin', 'content_editor', 'content_writer'].includes(homepageRole);
const homepageCanReview = () =>
  ['platform_owner', 'marketing_admin', 'content_editor'].includes(homepageRole);
const homepageCanPublish = () =>
  ['platform_owner', 'marketing_admin', 'content_editor', 'content_publisher'].includes(homepageRole);
const canSaveHomepage = () => homepageCanEdit() && (
  !homepageItem || ['DRAFT', 'REVISION_REQUIRED', 'PUBLISHED', 'UNPUBLISHED'].includes(homepageItem.status)
);
const homeMessage = (text) => {
  byId('homepage-editor-result').textContent = text;
};

function homeButton(label, click) {
  const button = node('button', label, 'min-h-11 rounded border bg-white px-3 text-sm');
  button.type = 'button';
  button.addEventListener('click', click);
  return button;
}

function homeField(parent, label, item, key, maxLength, multiline = false) {
  const wrapper = node('label', label, 'grid min-w-0 gap-1 text-sm font-semibold');
  const control = node(multiline ? 'textarea' : 'input', '', 'w-full rounded border px-2 py-2 text-sm font-normal');
  control.value = item[key] ?? '';
  control.maxLength = maxLength;
  control.readOnly = !canSaveHomepage();
  if (multiline) control.rows = 2;
  control.addEventListener('input', () => {
    item[key] = control.value;
    homepageDirty = true;
  });
  wrapper.append(control);
  parent.append(wrapper);
}

function homeLinkFields(parent, label, link) {
  homeField(parent, label, link, 'label', 55);
  homeField(parent, 'Alamat ' + label.toLowerCase(), link, 'path', 100);
}

function renderHomepageFields() {
  const fields = byId('homepage-fields');
  fields.replaceChildren();
  for (const index of [0, 1, 2]) {
    homeField(fields, 'Judul utama baris ' + (index + 1), homepageCopy.headline, index, 48);
  }
  homeField(fields, 'Pengantar', homepageCopy, 'intro', 400, true);
  homeField(fields, 'Judul SEO', homepageCopy, 'seo_title', 100);
  homeField(fields, 'Deskripsi SEO', homepageCopy, 'seo_description', 240, true);
  homeField(fields, 'Teks alternatif foto', homepageCopy, 'image_alt', 180);
  homeLinkFields(fields, 'Tombol utama', homepageCopy.primary);
  homeLinkFields(fields, 'Tombol kedua', homepageCopy.secondary);

  const sections = byId('homepage-sections');
  sections.replaceChildren();
  for (const [index, section] of homepageCopy.sections.entries()) {
    const details = node('details', '', 'rounded-lg border bg-slate-50 p-3');
    details.append(node('summary', section.title, 'cursor-pointer font-medium'));
    const block = node('div', '', 'mt-3 grid gap-2');
    const visibility = node('label', ' Sembunyikan bagian', 'text-sm');
    const hide = document.createElement('input');
    hide.type = 'checkbox';
    hide.checked = section.hidden;
    hide.disabled = !canSaveHomepage();
    hide.addEventListener('change', () => {
      section.hidden = hide.checked;
      homepageDirty = true;
    });
    visibility.prepend(hide);
    block.append(visibility);
    for (const [delta, label] of [[-1, 'Naikkan bagian'], [1, 'Turunkan bagian']]) {
      const next = index + delta;
      if (canSaveHomepage() && next >= 0 && next < homepageCopy.sections.length) {
        block.append(homeButton(label, () => {
          homepageCopy.sections.splice(index, 1);
          homepageCopy.sections.splice(next, 0, section);
          homepageDirty = true;
          renderHomepageFields();
          const moved = sections.children[next];
          moved.open = true;
          moved.querySelector('summary').focus();
        }));
      }
    }
    homeField(block, 'Judul bagian', section, 'title', 110);
    homeField(block, 'Isi bagian', section, 'body', 520, true);
    if (section.note) homeField(block, 'Catatan', section, 'note', 180);
    if (section.action) homeLinkFields(block, 'Tombol bagian', section.action);
    for (const item of section.items) {
      const card = node('fieldset', '', 'grid gap-2 rounded border bg-white p-2');
      card.append(node('legend', 'Kartu', 'px-1 text-sm font-semibold'));
      homeField(card, 'Judul kartu', item, 'title', 85);
      homeField(card, 'Isi kartu', item, 'body', 300, true);
      if (item.link) homeLinkFields(card, 'Tautan kartu', item.link);
      block.append(card);
    }
    details.append(block);
    sections.append(details);
  }

  const questions = byId('homepage-questions');
  questions.replaceChildren();
  for (const qa of homepageCopy.faq) {
    const group = node('fieldset', '', 'grid gap-2 rounded border p-2');
    homeField(group, 'Pertanyaan', qa, 'question', 140);
    homeField(group, 'Jawaban', qa, 'answer', 520, true);
    questions.append(group);
  }
}

let homepageChapter = 'beginning';

const chapterNames = {
  beginning: 'Awal perjalanan', starter: 'Starter', builder: 'Builder', grower: 'Grower',
  scaler: 'Scaler', expander: 'Expander', academy: 'Business Academy',
  investment: 'Investment Ready', purpose: 'Tujuan kami', future: 'Bab berikutnya',
};
const awards = {
  '': 'Tanpa lencana', first_sale: 'First Sale', thirty_days: '30 Days Strong',
  profit_master: 'Profit Master', customer_champion: 'Customer Champion',
  team_builder: 'Team Builder', hundred_million: '100 Million Club', second_store: 'Second Store',
  multi_outlet: 'Multi-Outlet', expansion_ready: 'Expansion Ready', investment_ready: 'Investment Ready',
};

function homeSelect(parent, label, item, key, choices) {
  const wrapper = node('label', label, 'grid min-w-0 gap-1 text-sm font-semibold');
  const select = node('select', '', 'w-full rounded border bg-white px-2 py-2 text-sm font-normal');
  for (const [value, description] of Object.entries(choices)) {
    const option = node('option', description);
    option.value = value;
    select.append(option);
  }
  select.value = item[key] ?? '';
  select.disabled = !canSaveHomepage();
  select.addEventListener('change', () => {
    item[key] = select.value || null;
    homepageDirty = true;
  });
  wrapper.append(select);
  parent.append(wrapper);
}

function scrollHomepagePreview() {
  const frame = byId('homepage-preview-frame');
  if (frame.hidden) return;
  const chapter = frame.contentDocument?.getElementById('bab-' + homepageChapter);
  const viewport = frame.contentWindow;
  if (chapter && viewport) {
    const top = chapter.getBoundingClientRect().top + viewport.scrollY;
    viewport.scrollTo({top: Math.max(0, top - 105), behavior: 'instant'});
  }
}

function sizeHomepagePreview() {
  const viewport = byId('homepage-preview-viewport');
  const frame = byId('homepage-preview-frame');
  if (frame.hidden) return;
  const selected = byId('homepage-preview-size').value;
  const width = {full: 1440, tablet: 768, mobile: 390}[selected];
  const scale = Math.min(1, Math.max(1, viewport.clientWidth) / width);
  const height = {full: 900, tablet: 1024, mobile: 844}[selected];
  frame.style.width = width + 'px';
  frame.style.height = height + 'px';
  frame.style.transform = 'scale(' + scale + ')';
  viewport.style.height = Math.ceil(height * scale) + 'px';
}

function renderHomepageChapters(restoreFocus = false) {
  const chapters = homepageCopy.cinematic.chapters;
  const nav = byId('homepage-chapters');
  const fields = byId('homepage-chapter-fields');
  nav.replaceChildren();
  fields.replaceChildren();
  const selected = chapters.find((chapter) => chapter.scene === homepageChapter) || chapters[0];
  const position = chapters.indexOf(selected);
  for (const chapter of chapters) {
    const button = homeButton(chapterNames[chapter.scene] + (chapter.hidden ? ' · Tersembunyi' : ''), () => {
      homepageChapter = chapter.scene;
      renderHomepageChapters(true);
      scrollHomepagePreview();
    });
    button.classList.add('text-left');
    button.setAttribute('aria-current', chapter === selected ? 'true' : 'false');
    if (chapter === selected) button.classList.add('border-teal-700', 'font-bold');
    nav.append(button);
    if (restoreFocus && chapter === selected) button.focus();
  }
  byId('homepage-chapter-title').textContent = chapterNames[selected.scene];
  const order = node('div', '', 'flex flex-wrap gap-2');
  for (const [delta, label] of [[-1, 'Geser ke atas'], [1, 'Geser ke bawah']]) {
    const next = position + delta;
    if (canSaveHomepage() && position >= 6 && position <= 8 && next >= 6 && next <= 8) {
      order.append(homeButton(label, () => {
        chapters.splice(position, 1);
        chapters.splice(next, 0, selected);
        homepageDirty = true;
        renderHomepageChapters(true);
      }));
    }
  }
  if (order.childElementCount) fields.append(order);
  if (position !== 0 && position !== chapters.length - 1) {
    const visibility = node('label', ' Sembunyikan bab', 'text-sm');
    const hide = document.createElement('input');
    hide.type = 'checkbox';
    hide.checked = selected.hidden;
    hide.disabled = !canSaveHomepage();
    hide.addEventListener('change', () => {
      selected.hidden = hide.checked;
      homepageDirty = true;
      nav.children[position].textContent = chapterNames[selected.scene] + (selected.hidden ? ' · Tersembunyi' : '');
    });
    visibility.prepend(hide);
    fields.append(visibility);
  }
  homeField(fields, 'Nama di navigasi', selected, 'nav', 36);
  homeField(fields, 'Label di atas judul', selected, 'eyebrow', 60);
  homeField(fields, 'Judul bab', selected, 'title', 116, true);
  homeField(fields, 'Subjudul', selected, 'subtitle', 230);
  homeField(fields, 'Isi bab', selected, 'copy', 270, true);
  homeField(fields, 'Catatan', selected, 'note', 230, true);

  for (const [key, label] of [['primary', 'Tombol utama'], ['secondary', 'Tombol kedua']]) {
    const button = selected[key];
    if (button) homeLinkFields(fields, label, button);
    if (canSaveHomepage()) fields.append(homeButton((button ? 'Hapus ' : 'Tambah ') + label.toLowerCase(), () => {
      selected[key] = button ? null : {label: 'Mulai Gratis', path: '/app'};
      homepageDirty = true;
      renderHomepageChapters(true);
    }));
  }
  homeSelect(fields, 'Fokus aset 3D', selected, 'focus', {world: 'Lingkungan usaha', equipment: 'Peralatan', milestone: 'Pencapaian'});
  homeSelect(fields, 'Preset adegan', selected, 'look', {daylight: 'Terang', dusk: 'Sore'});
  homeSelect(fields, 'Preset kamera', selected, 'camera', {natural: 'Sesuai bab', detail: 'Detail', wide: 'Lebar'});
  homeSelect(fields, 'Transisi', selected, 'transition', {soft: 'Halus', steady: 'Bertahap', hold: 'Tahan fokus'});
  homeSelect(fields, 'Pratinjau pencapaian', selected, 'achievement', awards);
  homeSelect(fields, 'Gambar untuk mode ringan', selected, 'poster', chapterNames);
  homeField(fields, 'Teks alternatif gambar', selected, 'alt', 170, true);

  const metrics = node('fieldset', '', 'grid gap-2 rounded border p-2');
  metrics.append(node('legend', 'Contoh omzet, outlet, dan indikator', 'px-1 text-sm font-bold'));
  for (const [i, metric] of selected.metrics.entries()) {
    homeField(metrics, 'Label contoh ' + (i + 1), metric, 'label', 48);
    homeField(metrics, 'Nilai contoh ' + (i + 1), metric, 'value', 44);
    if (canSaveHomepage()) metrics.append(homeButton('Hapus contoh ' + (i + 1), () => {
      selected.metrics.splice(i, 1);
      homepageDirty = true;
      renderHomepageChapters(true);
    }));
  }
  if (canSaveHomepage() && selected.metrics.length < 3) {
    metrics.append(homeButton('Tambah contoh', () => {
      selected.metrics.push({label: 'Contoh omzet', value: 'Rp50 juta'});
      homepageDirty = true;
      renderHomepageChapters(true);
    }));
  }
  fields.append(metrics);
}

function homepageBody() {
  const content = structuredClone(homepageCopy);
  for (const chapter of content.cinematic.chapters) {
    for (const key of ['title','nav','eyebrow','copy','alt']) chapter[key] = chapter[key].trim();
    for (const key of ['subtitle','note']) chapter[key] = chapter[key]?.trim() || null;
  }
  return JSON.stringify(content);
}

function appendHomepageSchedule(actions, transition) {
  const label = node('label', 'Waktu publikasi', 'grid gap-1 text-xs');
  const date = node('input', '', 'rounded border bg-white p-1.5 text-sm');
  date.type = 'datetime-local';
  date.setAttribute('aria-describedby', 'homepage-zone');
  const zone = node('small', Intl.DateTimeFormat().resolvedOptions().timeZone, 'text-slate-600');
  zone.id = 'homepage-zone';
  label.append(date, zone);
  actions.append(label, homeButton('Jadwalkan publikasi', () => {
    const at = new Date(date.value);
    if (!Number.isFinite(at.getTime()) || at.getTime() <= Date.now()) {
      homeMessage('Pilih waktu publikasi yang masih akan datang.');
      date.focus();
      return;
    }
    transition('SCHEDULED', at.toISOString());
  }));
}

async function loadHomepage(role = homepageRole) {
  homepageRole = role;
  const data = await api('GET', '/api/v1/content/homepage');
  homepageItem = data.item;
  homepageCopy = homepageItem ? JSON.parse(homepageItem.body_markdown) : data.template;
  homepageCopy.cinematic ??= structuredClone(data.template.cinematic);
  homepageDirty = false;
  const state = homepageItem;
  byId('homepage-state').textContent = state ?
    'Revisi ' + state.version + ' · ' + state.status +
      (state.published_at && state.status !== 'PUBLISHED' ? ' · Revisi sebelumnya tayang' : '') +
      (state.scheduled_at ? ' · ' + new Date(state.scheduled_at).toLocaleString('id-ID') : '') :
    'Beranda standar tayang. Kamu dapat membuat draf pertama.';
  byId('homepage-save').disabled = !canSaveHomepage();
  byId('homepage-metrics').hidden = !['platform_owner', 'marketing_admin'].includes(homepageRole);
  const frame = byId('homepage-preview-frame');
  frame.hidden = true;
  frame.removeAttribute('src');
  previewHtml = null;
  byId('homepage-preview-placeholder').hidden = false;
  byId('homepage-preview-viewport').style.height = '';
  renderHomepageFields();
  renderHomepageChapters();

  const actions = byId('homepage-editor-actions');
  actions.replaceChildren();
  if (!state) return;

  const transitions = [];
  if (homepageCanEdit() && ['DRAFT', 'REVISION_REQUIRED'].includes(state.status)) {
    transitions.push(['IN_REVIEW', 'Ajukan tinjauan beranda']);
  }
  if (homepageCanReview() && state.status === 'IN_REVIEW') {
    transitions.push(['APPROVED', 'Setujui beranda'], ['REVISION_REQUIRED', 'Minta revisi']);
  }
  if (homepageCanPublish() && ['APPROVED', 'SCHEDULED'].includes(state.status)) {
    transitions.push(['PUBLISHED', 'Terbitkan beranda']);
  }
  if (homepageCanPublish() && state.status === 'SCHEDULED') {
    transitions.push(['APPROVED', 'Batal jadwal']);
  }
  if (homepageCanPublish() && state.published_at) transitions.push(['UNPUBLISHED', 'Tarik beranda kustom']);
  const transition = (target_status, scheduled_at) => {
    if (homepageDirty) {
      homeMessage('Simpan suntingan sebelum mengubah status.');
      return;
    }
    return runHomepageAction(async () => {
      await api('POST', '/api/v1/content/' + encodeURIComponent(state.id) + '/transition',
        { target_status, scheduled_at, expected_version: state.version });
      await loadHomepage();
      homeMessage('Status revisi diperbarui.');
    });
  };
  for (const [status, label] of transitions) {
    actions.append(homeButton(label, () => transition(status)));
  }
  if (homepageCanPublish() && state.status === 'APPROVED') appendHomepageSchedule(actions, transition);
  const history = byId('homepage-revision-select');
  history.replaceChildren();
  byId('homepage-revisions').hidden = data.revisions.length === 0;
  for (const revision of data.revisions) {
    const option = node('option', 'v' + revision.version + ' · ' + revision.edited_by + ' · ' + revision.created_at, '');
    option.value = revision.version;
    history.append(option);
  }
  byId('homepage-restore').disabled = !canSaveHomepage() || !homepageCanReview();
}

async function runHomepageAction(action) {
  try {
    await action();
  } catch (error) {
    homeMessage(error.message);
  }
}

byId('homepage-edit-form').addEventListener('submit', (event) => {
  event.preventDefault();
  runHomepageAction(async () => {
    const body = { title: 'Beranda', excerpt: homepageCopy.intro, body_markdown: homepageBody() };
    if (homepageItem) {
      await api('PUT', '/api/v1/content/' + encodeURIComponent(homepageItem.id), {
        ...body, expected_version: homepageItem.version,
      });
    } else {
      await api('POST', '/api/v1/content', { ...body, slug: 'website-beranda', content_type: 'LANDING_PAGE', category: 'Website' });
    }
    await loadHomepage();
    homeMessage('Draf tersimpan.');
  });
});

byId('homepage-preview').addEventListener('click', () => runHomepageAction(async () => {
  const result = await api('POST', '/api/v1/content/homepage/preview', {
    body_markdown: homepageBody(),
  });
  const frame = byId('homepage-preview-frame');
  previewHtml = result.html;
  if (!frame.hasAttribute('src')) frame.src = '/studio/cinematic-preview';
  else sendHomepagePreview();
  frame.hidden = false;
  byId('homepage-preview-placeholder').hidden = true;
  sizeHomepagePreview();
  homeMessage('Pratinjau privat terbuka.');
}));
byId('homepage-preview-size').addEventListener('change', (event) => {
  sizeHomepagePreview();
  scrollHomepagePreview();
});
function sendHomepagePreview() {
  const frame = byId('homepage-preview-frame');
  if (previewHtml && frame.contentDocument?.documentElement.hasAttribute('data-preview-document')) {
    frame.contentWindow.postMessage({type: 'cinematic-preview', html: previewHtml}, location.origin);
  }
}
byId('homepage-preview-frame').addEventListener('load', sendHomepagePreview);
addEventListener('message', (event) => {
  const frame = byId('homepage-preview-frame');
  if (event.source === frame.contentWindow && event.origin === location.origin && event.data === 'cinematic-preview-ready') {
    scrollHomepagePreview();
  }
});
if ('ResizeObserver' in window) {
  new ResizeObserver(sizeHomepagePreview).observe(byId('homepage-preview-viewport'));
}
byId('homepage-reload').addEventListener('click', () => {
  if (!homepageDirty || confirm('Muat ulang dan buang suntingan yang belum disimpan?')) {
    runHomepageAction(() => loadHomepage());
  }
});
byId('homepage-restore').addEventListener('click', () => runHomepageAction(async () => {
  if (homepageDirty) {
    homeMessage('Simpan suntingan sebelum memulihkan revisi.');
    return;
  }
  await api('POST', '/api/v1/content/' + encodeURIComponent(homepageItem.id) + '/restore', {
    version: Number(byId('homepage-revision-select').value),
  });
  await loadHomepage();
  homeMessage('Revisi dipulihkan sebagai draf.');
}));


byId('homepage-metrics-load').addEventListener('click', async () => {
  const status = byId('homepage-metrics-status');
  const output = byId('homepage-metrics-output');
  status.textContent = 'Memuat ringkasan…';
  output.replaceChildren();
  try {
    const {engagement, activation} = await api('GET', '/api/v1/content/homepage/metrics');
    const publicCounts = {
      homepage_view: 'Kunjungan beranda', first_chapter: 'Pembuka dilihat', chapter_view: 'Bab dilihat',
      industry_selected: 'Industri dipilih', simulator_started: 'Simulasi dimulai',
      simulator_completed: 'Simulasi diteruskan ke POS', demo_started: 'Demo dimulai',
      demo_completed: 'Demo selesai', signup_started: 'Pendaftaran dimulai',
    };
    const merchantCounts = {
      signup_completed: 'Usaha terdaftar', first_product: 'Produk pertama dibuat',
      first_real_sale: 'Transaksi nyata pertama selesai',
    };
    const counts = new Intl.NumberFormat('id-ID');
    const append = (name, value, cls = '') => output.append(
      node('dt', name, cls),
      node('dd', counts.format(value), 'text-right tabular-nums ' + cls),
    );
    for (const [event, label] of Object.entries(publicCounts)) {
      const rows = engagement.filter(row => row.event === event);
      append(label, rows.reduce((total, row) => total + row.count, 0));
      if (event === 'chapter_view' || event === 'industry_selected') {
        for (const row of rows) append(chapterNames[row.detail] || row.detail.replaceAll('_', ' '), row.count, 'text-slate-600 pl-2');
      }
    }
    for (const [key, label] of Object.entries(merchantCounts)) append(label, activation[key], 'font-semibold');
    status.textContent = '';
  } catch (error) {
    status.textContent = error.message;
  }
});
