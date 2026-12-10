let homepageItem;
let homepageCopy;
let homepageRole;
let homepageDirty = false;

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

async function loadHomepage(role = homepageRole) {
  homepageRole = role;
  const data = await api('GET', '/api/v1/content/homepage');
  homepageItem = data.item;
  homepageCopy = homepageItem ? JSON.parse(homepageItem.body_markdown) : data.template;
  homepageDirty = false;
  const state = homepageItem;
  byId('homepage-state').textContent = state ?
    'Revisi ' + state.version + ' · ' + state.status +
      (state.published_at && state.status !== 'PUBLISHED' ? ' · Revisi sebelumnya tayang' : '') :
    'Beranda standar tayang. Kamu dapat membuat draf pertama.';
  byId('homepage-save').disabled = !canSaveHomepage();
  byId('homepage-preview-frame').hidden = true;
  renderHomepageFields();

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
  if (homepageCanPublish() && state.status === 'APPROVED') transitions.push(['PUBLISHED', 'Terbitkan beranda']);
  if (homepageCanPublish() && state.published_at) transitions.push(['UNPUBLISHED', 'Tarik beranda kustom']);
  for (const [target_status, label] of transitions) {
    actions.append(homeButton(label, async () => {
      if (homepageDirty) {
        homeMessage('Simpan suntingan sebelum mengubah status.');
        return;
      }
      await runHomepageAction(async () => {
        await api('POST', '/api/v1/content/' + encodeURIComponent(state.id) + '/transition',
          { target_status, expected_version: state.version });
        await loadHomepage();
        homeMessage('Status revisi diperbarui.');
      });
    }));
  }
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
    const body = { title: 'Beranda', excerpt: homepageCopy.intro, body_markdown: JSON.stringify(homepageCopy) };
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
    body_markdown: JSON.stringify(homepageCopy),
  });
  const frame = byId('homepage-preview-frame');
  frame.srcdoc = result.html;
  frame.hidden = false;
  homeMessage('Pratinjau privat terbuka.');
}));
byId('homepage-preview-size').addEventListener('change', (event) => {
  const frame = byId('homepage-preview-frame');
  frame.classList.remove('max-w-[390px]', 'max-w-[768px]');
  const widthClass = { mobile: 'max-w-[390px]', tablet: 'max-w-[768px]' }[event.target.value];
  if (widthClass) frame.classList.add(widthClass);
});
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
