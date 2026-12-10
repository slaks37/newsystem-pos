let guideItem;
let guideRole;

async function guideOperation(action) {
  try { await action(); }
  catch (error) { byId('growth-guide-result').textContent = error.message; }
}

async function loadGrowthGuide(role = guideRole) {
  guideRole = role;
  const response = await api('GET','/api/v1/content/growth-score-guide');
  guideItem = response.item;
  byId('growth-guide-title').value = guideItem?.title || 'Cara membaca hasil penilaian';
  byId('growth-guide-body').value = guideItem?.body_markdown || '';
  const state = {DRAFT:'Draf',IN_REVIEW:'Dalam tinjauan',REVISION_REQUIRED:'Perlu revisi',APPROVED:'Disetujui',PUBLISHED:'Terbit',UNPUBLISHED:'Ditarik'}[guideItem?.status];
  byId('growth-guide-state').textContent = state ? state + ' · versi ' + guideItem.version : 'Belum ada panduan CMS.';
  const edit = ['platform_owner','marketing_admin','content_editor','content_writer'].includes(role) &&
    (!guideItem || ['DRAFT','REVISION_REQUIRED','PUBLISHED','UNPUBLISHED'].includes(guideItem.status));
  byId('growth-guide-save').disabled = !edit;
  byId('growth-guide-title').readOnly = !edit;
  byId('growth-guide-body').readOnly = !edit;
  const actions = byId('growth-guide-actions');
  actions.replaceChildren();
  if (!guideItem) return;
  const review = ['platform_owner','marketing_admin','content_editor'].includes(role);
  const publish = ['platform_owner','marketing_admin','content_publisher'].includes(role);
  const choices=[];
  if (edit && ['DRAFT','REVISION_REQUIRED'].includes(guideItem.status)) choices.push(['IN_REVIEW','Ajukan tinjauan']);
  if (review && guideItem.status==='IN_REVIEW') choices.push(['APPROVED','Setujui'],['REVISION_REQUIRED','Minta revisi']);
  if (publish && guideItem.status==='APPROVED') choices.push(['PUBLISHED','Terbitkan panduan']);
  if (publish && guideItem.published_at) choices.push(['UNPUBLISHED','Tarik dari publik']);
  for (const [target_status,label] of choices) {
    const button=node('button',label,'min-h-11 rounded border px-3');
    button.type='button';
    button.addEventListener('click',()=>guideOperation(async ()=>{
      await api('POST','/api/v1/content/'+encodeURIComponent(guideItem.id)+'/transition',{
        target_status,expected_version:guideItem.version,
      });
      await loadGrowthGuide();
      byId('growth-guide-result').textContent='Status panduan diperbarui.';
    }));
    actions.append(button);
  }
}

byId('growth-guide-form').addEventListener('submit',(event)=>{
  event.preventDefault();
  guideOperation(async ()=>{
    const title=byId('growth-guide-title').value;
    const body_markdown=byId('growth-guide-body').value;
    const body={title,body_markdown,excerpt:'Panduan indikator Growth Score'};
    if (guideItem) {
      await api('PUT','/api/v1/content/'+encodeURIComponent(guideItem.id),{...body,expected_version:guideItem.version});
    } else {
      await api('POST','/api/v1/content',{...body,slug:'growth-score-guide',content_type:'LANDING_PAGE',category:'Website'});
    }
    await loadGrowthGuide();
    byId('growth-guide-result').textContent='Draf panduan tersimpan.';
  });
});
