let scoreEditor;
let scoreEditorRole;
let scoreDraftRequest;
const scoreLabels = {
  financial_health: 'Kesehatan keuangan', sales_growth: 'Pertumbuhan penjualan',
  operations: 'Keunggulan operasional', governance: 'Tata kelola',
  customer_growth: 'Pertumbuhan pelanggan', learning: 'Pembelajaran dan pengembangan',
};
const scoreRulesPath = '/api/v1/platform/growth-score/rules';

function scoreControl(tag, text, className) {
  const node = document.createElement(tag);
  node.className = className;
  node.textContent = text;
  return node;
}

async function runScoreEditor(action) {
  const result = byId('growth-rule-result');
  try { await action(); }
  catch (error) { result.textContent = error.message; }
}

function scoreRulesFromForm() {
  const criteria = [...byId('growth-rule-dimensions').children].map((row) => {
    const values = { dimension: row.dataset.dimension };
    for (const input of row.querySelectorAll('input')) values[input.name] = input.valueAsNumber;
    return values;
  });
  return {
    window_days: byId('growth-rule-days').valueAsNumber,
    min_sale_days: byId('growth-rule-sale-days').valueAsNumber,
    min_coverage_pct: byId('growth-rule-coverage').valueAsNumber,
    min_customer_link_pct: byId('growth-rule-customers').valueAsNumber,
    criteria,
  };
}

function renderScoreRule() {
  const current = scoreEditor.versions.find((rule) => rule.version === Number(byId('growth-rule-select').value));
  if (!current) return;
  byId('growth-rule-state').textContent = 'Metode terbit v' + scoreEditor.active_version + ' · versi dipilih v' + current.version + ' · revisi ' + current.revision;
  byId('growth-rule-days').value = current.rules.window_days;
  byId('growth-rule-sale-days').value = current.rules.min_sale_days;
  byId('growth-rule-coverage').value = current.rules.min_coverage_pct;
  byId('growth-rule-customers').value = current.rules.min_customer_link_pct;
  byId('growth-rule-note').value = '';
  const dimensions = byId('growth-rule-dimensions');
  dimensions.replaceChildren();
  for (const criterion of current.rules.criteria) {
    const row = scoreControl('fieldset', '', 'grid grid-cols-2 gap-2 rounded-lg border p-3');
    row.dataset.dimension = criterion.dimension;
    row.append(scoreControl('legend', scoreLabels[criterion.dimension], 'font-semibold text-sm'));
    for (const [name, label] of [
      ['weight_pct','Bobot (%)'], ['floor_bps','Ambang skor 0'], ['target_bps','Ambang skor 100'], ['minimum_records','Minimum bukti'],
    ]) {
      const field = scoreControl('label',label,'text-xs');
      const input = scoreControl('input','','mt-1 block w-full min-w-0 rounded border px-2 py-1 text-sm');
      input.type = 'number';
      input.required = true;
      input.name = name;
      input.value = criterion[name];
      field.append(input);
      row.append(field);
    }
    dimensions.append(row);
  }
  byId('growth-rule-save').disabled = current.status !== 'draft';
  const actions = byId('growth-rule-actions');
  actions.replaceChildren();
  const options = current.status === 'draft' ? [['submit','Ajukan tinjauan']] :
    current.status === 'in_review' ? [['approve','Setujui'],['return','Kembalikan draf']] :
    current.status === 'approved' && scoreEditorRole === 'platform_owner' ? [['publish','Terbitkan aturan']] : [];
  for (const [action,label] of options) {
    const button = scoreControl('button',label,'min-h-11 rounded border px-3');
    button.type = 'button';
    button.addEventListener('click', () => runScoreEditor(async () => {
      if (!byId('growth-rule-note').reportValidity()) return;
      await api('POST',scoreRulesPath+'/'+current.version+'/'+action,{
        revision:current.revision,change_note:byId('growth-rule-note').value,
      });
      await loadScoreRules(scoreEditorRole,current.version);
      byId('growth-rule-result').textContent='Status aturan diperbarui.';
    }));
    actions.append(button);
  }
}

async function loadScoreRules(role, chosen) {
  if (!['platform_owner','platform_admin'].includes(role)) return;
  scoreEditorRole = role;
  scoreEditor = await api('GET',scoreRulesPath);
  const selector = byId('growth-rule-select');
  selector.replaceChildren();
  for (const version of scoreEditor.versions) {
    const status = {draft:'Draf',in_review:'Ditinjau',approved:'Disetujui',published:'Terbit'}[version.status];
    const option = scoreControl('option','Versi '+version.version+' · '+status,'');
    option.value = version.version;
    selector.append(option);
  }
  selector.value = chosen ?? scoreEditor.active_version;
  renderScoreRule();
  byId('growth-rule-console').hidden = false;
}

byId('growth-rule-select').addEventListener('change', renderScoreRule);
byId('growth-rule-reload').addEventListener('click', () => runScoreEditor(() => loadScoreRules(scoreEditorRole)));

async function persistScoreRule(copy) {
  const form = byId('growth-rule-form');
  if (!form.reportValidity()) return;
  const version = Number(byId('growth-rule-select').value);
  const current = scoreEditor.versions.find((rule) => rule.version === version);
  const input = {rules:scoreRulesFromForm(),change_note:byId('growth-rule-note').value};
  if (copy) {
    const fingerprint = JSON.stringify(input);
    if (scoreDraftRequest?.fingerprint !== fingerprint) scoreDraftRequest={fingerprint,key:crypto.randomUUID()};
    input.request_id=scoreDraftRequest.key;
  } else {
    input.revision = current.revision;
  }
  const result = await api(copy?'POST':'PUT',copy?scoreRulesPath:scoreRulesPath+'/'+version,input);
  scoreDraftRequest = null;
  await loadScoreRules(scoreEditorRole,result.version);
  byId('growth-rule-result').textContent='Draf aturan tersimpan.';
}

byId('growth-rule-form').addEventListener('submit',(event)=>{
  event.preventDefault();
  runScoreEditor(()=>persistScoreRule(false));
});
byId('growth-rule-copy').addEventListener('click',()=>runScoreEditor(()=>persistScoreRule(true)));
byId('growth-rule-preview').addEventListener('click',()=>runScoreEditor(async ()=>{
  const output=await api('POST',scoreRulesPath+'/preview',scoreRulesFromForm());
  const summary=byId('growth-rule-simulation');
  summary.replaceChildren();
  const scoreLabel=(report)=>report.score===null?'Data belum cukup':report.score+'/100';
  for (const scenario of output.scenarios) {
    const tile=scoreControl('li','','rounded-lg border bg-slate-50 p-3');
    tile.append(
      scoreControl('strong',scenario.name,'text-slate-900'),
      scoreControl('p','Metode aktif '+scoreLabel(scenario.active)+' · uji metode baru '+scoreLabel(scenario.proposed),''),
      scoreControl('p','Cakupan metode baru '+scenario.proposed.coverage_pct+'%','text-slate-600'),
    );
    summary.append(tile);
  }
  byId('growth-rule-result').textContent='Simulasi memakai contoh sintetis dengan catatan lengkap dan tanpa biaya tercatat.';
}));
