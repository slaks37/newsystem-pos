function node(tag, text, className) {
  const element = document.createElement(tag);
  element.className = className;
  element.textContent = text;
  return element;
}
async function loadContent() {
  const data = await api('GET', '/api/v1/content');
  const list = byId('content-list');
  list.replaceChildren();
  for (const item of data.items || []) {
    if (item.content_type === 'LANDING_PAGE' && ['website-beranda','growth-score-guide'].includes(item.slug)) continue;
    const row = node('div', '', 'py-3 flex flex-wrap items-center justify-between gap-2');
    const metadata = document.createElement('div');
    metadata.append(
      node('div', item.title + ' · ' + item.status, 'font-semibold'),
      node('div', '/' + (item.content_type === 'BUSINESS_NEWS' ? 'news' : 'blog') + '/' + item.slug + ' · v' + item.version + ' · ' + item.author_name, 'text-xs text-slate-500'),
    );
    const actions = node('div', '', 'flex flex-wrap gap-1.5 text-xs');
    for (const [target_status, label] of [
      ['IN_REVIEW', 'Ajukan tinjauan'], ['APPROVED', 'Setujui'],
      ['PUBLISHED', 'Terbitkan'], ['UNPUBLISHED', 'Tarik dari publikasi'],
    ]) {
      const allowed = {
        IN_REVIEW: homepageCanEdit() && ['DRAFT','REVISION_REQUIRED'].includes(item.status),
        APPROVED: homepageCanReview() && item.status === 'IN_REVIEW',
        PUBLISHED: homepageCanPublish() && ['APPROVED','SCHEDULED'].includes(item.status),
        UNPUBLISHED: homepageCanPublish() && item.status === 'PUBLISHED',
      };
      if (!allowed[target_status]) continue;
      const button = node('button', label, 'rounded border px-2 py-1');
      button.type = 'button';
      button.addEventListener('click', async () => {
        try {
          await api('POST', '/api/v1/content/' + encodeURIComponent(item.id) + '/transition', { target_status });
          await loadContent();
        } catch (err) { alert(err.message); }
      });
      actions.append(button);
    }
    if (item.content_type === 'BLOG_ARTICLE') {
      const review = document.createElement('details');
      review.append(node('summary','Baca isi dan metadata','cursor-pointer font-semibold'),
        node('p',item.seo_title || 'Judul pencarian mengikuti judul artikel.','font-semibold'),
        node('p',item.seo_description || item.excerpt,'text-sm'),
        node('div',item.body_markdown,'text-sm whitespace-pre-wrap break-words'));
      metadata.append(review);
      if (item.status === 'SCHEDULED') metadata.append(node('p', 'Jadwal WIB · ' + new Date(item.scheduled_at).toLocaleString('id-ID',{timeZone:'Asia/Jakarta'}),'text-sm'));
      if (homepageCanPublish() && ['APPROVED','SCHEDULED'].includes(item.status)) {
        const schedule = item.status === 'APPROVED';
        const input = document.createElement('input');
        input.type = 'datetime-local';
        input.setAttribute('aria-label','Waktu terbit WIB');
        if (schedule) actions.append(input);
        const submit = node('button',schedule ? 'Jadwalkan WIB' : 'Batalkan jadwal','rounded border px-2 py-1');
        submit.type = 'button';
        submit.onclick = async () => {
          if (schedule && !input.value) return alert('Pilih tanggal dan jam WIB. Pemeriksaan jadwal setiap lima menit.');
          submit.disabled = true;
          try {
            await api('POST','/api/v1/content/'+encodeURIComponent(item.id)+'/transition',{
              target_status:schedule ? 'SCHEDULED':'APPROVED',
              scheduled_at:schedule ? new Date(input.value+'+07:00').toISOString():null,
              expected_version:item.version
            });
            await loadContent();
          } catch(err) { alert(err.message); submit.disabled=false; }
        };
        actions.append(submit);
      }
    }
    row.append(metadata, actions);
    list.append(row);
  }
  if (!list.children.length) list.append(node('p', 'Belum ada konten.', 'text-xs text-slate-500 py-4'));
}
/* HOMEPAGE_EDITOR */
/* GROWTH_GUIDE */
async function loadEditorial(session) {
  homepageRole = session.role;
  byId('blog-settings').hidden=!['platform_owner','marketing_admin'].includes(homepageRole);
  byId('draft-form').closest('section').hidden = !homepageCanEdit();
  await Promise.all([loadContent(), loadHomepage(session.role), loadGrowthGuide(session.role)]);
}
document.getElementById('draft-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  try {
    await api('POST', '/api/v1/content', {
      slug: document.getElementById('art-slug').value,
      title: document.getElementById('art-title').value,
      category: document.getElementById('art-cat').value,
      content_type: document.getElementById('art-type').value,
      excerpt: document.getElementById('art-excerpt').value,
      body_markdown: document.getElementById('art-body').value
    });
    e.target.reset();
    await loadContent();
  } catch (err) { alert(err.message); }
});
document.getElementById('btn-refresh-content').addEventListener('click', loadContent);

const editors = document.querySelectorAll('#portal-cms > [data-editor]');
const editorButtons = document.querySelectorAll('#cms-menu button');
editorButtons.forEach((button,index) => {
  button.onclick = () => {
    editors.forEach((editor,i) => {
      editor.hidden = i !== index;
      editorButtons[i].setAttribute('aria-pressed',String(i === index));
    });
  };
});

let blogExpiry;
function clearBlogKey(){
  clearTimeout(blogExpiry);
  byId('blog-key-box').hidden=true;
  byId('blog-key').value='';
}
async function blogSettings(action){
  const feedback=byId('blog-feedback');
  clearBlogKey();
  feedback.textContent='';
  try {
    const data=await api(action?'POST':'GET','/api/v1/content/blog-automation',action?{action}:undefined);
    if(action==='pair'){
      byId('blog-key').value=data.code;
      byId('blog-key-box').hidden=false;
      blogExpiry=setTimeout(clearBlogKey,600000);
      return;
    }
    byId('blog-connection').textContent=data.connected_until?'Izin aktif hingga '+new Date(data.connected_until*1000).toLocaleString('id-ID',{timeZone:'Asia/Jakarta'})+' WIB':'Belum terhubung';
    byId('blog-schedule').textContent=data.enabled?'Aktif · setiap hari pukul 08.00 WIB':'Dijeda';
    byId('blog-next').textContent=data.enabled?'Berikutnya · '+(data.next_title||'Menunggu persiapan'):'';
    byId('blog-last').textContent=data.last_title?'Terakhir terbit · '+data.last_title:'';
    const toggle=byId('blog-toggle');
    toggle.textContent=data.enabled?'Jeda autopost':'Aktifkan autopost';
    toggle.disabled=false;
    toggle.onclick=()=>blogSettings(data.enabled?'pause':'enable');
    feedback.textContent=data.last_error||'';
  } catch(e){ feedback.textContent=e.message; }
}
byId('blog-settings').addEventListener('click',()=>blogSettings());
byId('blog-pair').onclick=()=>blogSettings('pair');
byId('blog-refresh').onclick=()=>blogSettings();
byId('blog-revoke').onclick=()=>{if(confirm('Cabut semua izin ChatGPT untuk blog ini?'))blogSettings('revoke');};
byId('blog-copy').onclick=async()=>{
  try{await navigator.clipboard.writeText(byId('blog-key').value); byId('blog-feedback').textContent='Kode disalin. Tempel di halaman izin New System POS.';}
  catch{byId('blog-key').select();byId('blog-feedback').textContent='Gunakan Ctrl+C atau Cmd+C.';}
};
editorButtons.forEach(b=>{if(b.id!=='blog-settings')b.addEventListener('click',clearBlogKey);});
window.addEventListener('hashchange',clearBlogKey);
