const portalLoaders = {
  platform: loadPlatform,
  clients: async () => { await loadClients(); renderClients(); },
  transactions: async () => {},
  trends: async () => {},
  team: async () => { if (portalAccess.staff) await loadStaff(); },
  audit: loadAudit,
  score_rules: async session => loadScoreRules(session.role),
  cms: loadEditorial,
  kemitraan: loadPartnership,
};
const portalLinks = [...document.querySelectorAll('[data-portal-section]')];
const portalLoads = new Map();
let portalSession;
let portalAccess;
let portalSelection = 0;

async function openPortalSection() {
  if (!portalAccess) return;
  const requested = location.hash.slice(1);
  const allowed = portalLinks.filter((link) => !link.hidden);
  const active = allowed.find((link) => link.dataset.portalSection === requested) || allowed[0];
  const section = active?.dataset.portalSection;
  const selection = ++portalSelection;
  const feedback = byId('portal-feedback');
  const status = byId('portal-status');
  const retry = byId('portal-retry');

  for (const link of portalLinks) {
    const selected = link === active;
    if (selected) link.setAttribute('aria-current', 'page');
    else link.removeAttribute('aria-current');
    byId('portal-' + link.dataset.portalSection).hidden = true;
  }
  retry.hidden = true;
  feedback.hidden = false;
  if (!section) {
    status.textContent = 'Akun ini belum memiliki akses ke modul portal.';
    return;
  }
  if (requested !== section) history.replaceState(null, '', '#' + section);
  byId('page-title').textContent = section === 'platform' ? 'Ringkasan bisnis' :
    section === 'clients' ? 'Dashboard klien' : active.textContent;
  byId('reload-dashboard').hidden = !['platform','clients'].includes(section);
  if (section !== 'transactions') resetExplorer();
  window.scrollTo(0, 0);
  status.textContent = 'Memuat ruang kerja…';
  if (section === 'audit') portalLoads.delete(section);
  if (!portalLoads.has(section)) {
    portalLoads.set(section, portalLoaders[section](portalSession, portalAccess).catch((error) => {
      portalLoads.delete(section);
      throw error;
    }));
  }
  try {
    await portalLoads.get(section);
    if (selection !== portalSelection) return;
    feedback.hidden = true;
    byId('portal-' + section).hidden = false;
  } catch (error) {
    if (selection !== portalSelection) return;
    status.textContent = error.message;
    retry.hidden = false;
  }
}

bindPlatformLogin('portal', async (session) => {
  portalAccess = await api('GET', '/api/v1/platform/console/access');
  portalSession = session;
  for (const link of portalLinks) link.hidden = !portalAccess[link.dataset.portalSection];
  for (const panel of document.querySelectorAll('[data-platform-capability]')) {
    panel.hidden = !portalAccess[panel.dataset.platformCapability];
  }
  byId('portal-user').textContent = session.name;
  byId('portal-role').textContent = roles[session.role]?.[0] || session.role;
  if (portalAccess.team) setupStaff(session.role);
  byId('portal-account').hidden = false;
  void openPortalSection();
});
window.addEventListener('hashchange', openPortalSection);
byId('portal-retry').addEventListener('click', openPortalSection);

const icons = {
  platform:'M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z',
  clients:'M4 10v11h16V10 M2 10l3-7h14l3 7Q19 14 15 10Q12 14 9 10Q5 14 2 10 M9 21v-6h6v6',
  transactions:'M5 3h14v18l-4-2-3 2-3-2-4 2z M9 8h6 M9 13h4',
  cms:'M4 4h9M4 4v16h16v-9 M9 15l1-4 9-9 3 3-9 9z',
  kemitraan:'M8 7H3v13h18V7H8V3h8v4 M3 12q9 4 18 0 M12 12v4',
  trends:'M3 18l6-7 4 4 8-10 M15 5h6v6',
  score_rules:'M3 6h4m4 0h10 M3 17h10m4 0h4 M7 4h4v4H7z M13 15h4v4h-4z',
  audit:'M4 3h16v18H4z M8 8h8 M8 12h8 M8 16h4',
  team:'M15 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0 M3 21a8 7 0 0 1 16 0 M20 9v6 M17 12h6',
};
for (const link of portalLinks) {
  link.insertAdjacentHTML('afterbegin', '<svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round"><path d="'+icons[link.dataset.portalSection]+'"/></svg>');
}
const roles = {
  platform_owner:['Owner / Super Admin'],
  platform_admin:['Admin platform','Mengelola klien, transaksi dan akun operasional.'],
  support_agent:['Dukungan','Memeriksa transaksi dengan izin klien yang masih berlaku.'],
  security_analyst:['Analis keamanan','Melihat ringkasan dan memeriksa transaksi.'],
  finance_admin:['Admin keuangan','Melihat ringkasan bisnis platform.'],
  market_research_analyst:['Analis pasar','Melihat tren pasar agregat.'],
  marketing_admin:['Admin pemasaran','Mengelola konten, tinjauan dan publikasi.'],
  content_editor:['Editor','Menulis, meninjau dan menerbitkan konten.'],
  content_writer:['Penulis','Menulis draf dan mengajukan tinjauan.'],
  content_publisher:['Penerbit','Menerbitkan konten yang disetujui.'],
  dev_ops_engineer:['Teknisi operasional','Melihat ringkasan operasional.'],
};
function setupStaff(role) {
  const select = byId('staff-role');
  for (const [key,[label]] of Object.entries(roles)) {
    if (key === 'platform_owner') continue;
    if (role !== 'platform_owner' && ['platform_admin','security_analyst','finance_admin','dev_ops_engineer'].includes(key)) continue;
    select.add(new Option(label,key));
  }
  select.onchange = () => byId('role-description').textContent = roles[select.value]?.[1] || '';
}
function clearInvitation() {
  byId('staff-result').textContent = '';
  byId('clear-code').hidden = true;
  byId('staff-form').reset();
  byId('staff-form').hidden = false;
  byId('role-description').textContent = '';
}
byId('clear-code').onclick = clearInvitation;
byId('staff-form').onsubmit = async event => {
  event.preventDefault();
  const form = event.currentTarget;
  if (byId('staff-result').textContent && !byId('clear-code').hidden) return;
  const submit = form.querySelector('button');
  submit.disabled = true;
  try {
    const result = await api('POST','/api/v1/platform/auth/users',Object.fromEntries(new FormData(form)));
    clearInvitation();
    byId('staff-result').textContent = 'Akun ' + result.email + ' dibuat. Bagikan kode penyiapan secara pribadi sebelum ' +
      new Date(result.enrollment_expires_at * 1000).toLocaleString('id-ID') + ' · ' + result.enrollment_code;
    byId('clear-code').hidden = false;
    form.hidden = true;
    if (portalAccess.staff) void loadStaff().catch(showStaffError);
  } catch (err) { byId('staff-result').textContent = err.message; }
  finally { submit.disabled = false; }
};

const sectors = {food_beverage:'Kuliner',retail:'Ritel',laundry:'Laundry',carwash:'Cuci kendaraan',salon:'Salon'};
const formatNumber = value => value.toLocaleString('id-ID');
const shortDate = value => new Date(value).toLocaleDateString('id-ID',{day:'numeric',month:'short',year:'numeric'});
let directory, clientRows = [], clientPage = 0;
async function loadClients() {
  if (!directory) directory = api('GET','/api/v1/platform/clients').catch(error => {
    directory = null;
    throw error;
  });
  clientRows = (await directory).clients;
  const filter = byId('sector-filter');
  const previous = filter.value;
  filter.options.length = 1;
  for (const key of new Set(clientRows.map(row => row.sector))) filter.add(new Option(sectors[key] || key,key));
  filter.value = previous;
  if (filter.selectedIndex < 0) filter.selectedIndex = 0;
}
function clientRow(client, compact) {
  const row = node('div','','client-row');
  const info = node('div','','identity');
  info.append(node('strong',client.name,''),node('small',(sectors[client.sector] || client.sector)+' · '+shortDate(client.created_at),''));
  row.append(node('span',client.name.slice(0,2).toUpperCase(),'avatar'),info);
  if (!compact) {
    info.append(node('small',client.id,''));
    row.append(node('span',client.outlets+' cabang · '+client.devices+' perangkat',''));
    if (portalAccess.transactions) {
      const button = node('button','Periksa transaksi','');
      button.onclick = () => {
        byId('exp-merchant-id').value = client.id;
        byId('exp-purpose').value = '';
        resetExplorer();
        location.hash = 'transactions';
      };
      row.append(button);
    }
  } else row.append(node('span',client.outlets+' cabang',''));
  return row;
}
function renderClients() {
  const term = byId('search-client').value.trim().toLowerCase();
  const sector = byId('sector-filter').value;
  const matches = clientRows.filter(c => (!sector || c.sector === sector) && (c.name+' '+c.id).toLowerCase().includes(term));
  const start = clientPage * 10;
  byId('client-list').replaceChildren(...matches.slice(start,start+10).map(c => clientRow(c,false)));
  if (!matches.length) byId('client-list').textContent = 'Tidak ada klien yang sesuai.';
  byId('client-count').textContent = (matches.length ? (start+1)+'–'+Math.min(start+10,matches.length)+' dari ' : '')+matches.length+' klien';
  byId('prev-page').disabled = !clientPage;
  byId('next-page').disabled = start+10 >= matches.length;
}
byId('prev-page').onclick = () => { clientPage--; renderClients(); };
byId('next-page').onclick = () => { clientPage++; renderClients(); };
byId('search-client').oninput = byId('sector-filter').onchange = () => { clientPage = 0; renderClients(); };
byId('reload-dashboard').onclick = () => {
  directory = null;
  clientPage = 0;
  portalLoads.delete('platform');
  portalLoads.delete('clients');
  void openPortalSection();
};

async function loadPlatform(session, access) {
  const data = await api('GET','/api/v1/platform/overview');
  const hero = node('section','','sales');
  hero.append(node('span','Total penjualan klien',''),node('strong','Rp '+formatNumber(data.merchant_gmv_idr),''),
    node('p','Akumulasi transaksi selesai yang sudah tersinkron. Nilai ini milik klien dan tidak termasuk pendapatan platform.',''));
  const metrics = node('div','','metrics');
  for (const [label,value] of [
    ['Klien terdaftar',data.total_merchants],['Cabang',data.total_outlets],['Perangkat aktif',data.total_devices],
    ['Transaksi selesai',data.accepted_transactions],['Pengembalian dana',data.refunded_transactions],
    ['Koneksi MCP aktif',data.active_mcp_connections],['Konten terbit',data.published_content_items],
  ]) {
    const metric = node('div','','');
    metric.append(node('small',label,''),node('strong',formatNumber(value),''));
    metrics.append(metric);
  }
  byId('overview-json').replaceChildren(hero,metrics,node('small','Diperbarui '+new Date(data.generated_at).toLocaleString('id-ID'),''));
  if (!access.clients) return;
  await loadClients();
  byId('recent').replaceChildren(...clientRows.slice(0,5).map(c => clientRow(c,true)));
  const chart = byId('sectors');
  chart.replaceChildren();
  if (!clientRows.length) {
    byId('recent').textContent = 'Belum ada klien terdaftar.';
    chart.textContent = 'Belum ada data sektor.';
  }
  const counts = new Map();
  for (const {sector} of clientRows) counts.set(sector,(counts.get(sector)||0)+1);
  for (const [key,count] of [...counts].sort((a,b)=>b[1]-a[1])) {
    const label = node('label',sectors[key] || key,'sector');
    const bar = document.createElement('progress');
    bar.max = clientRows.length;
    bar.value = count;
    label.append(node('strong',count+'',''),bar);
    chart.append(label);
  }
}

function directoryEntry(title, subtitle, status) {
  const row = node('div','','client-row');
  const info = node('div','','identity');
  info.append(node('strong',title,''),node('small',subtitle,''));
  row.append(info,node('span',status,''));
  return row;
}
async function loadStaff() {
  const {staff} = await api('GET','/api/v1/platform/staff');
  byId('staff-list').replaceChildren(...staff.map(person => directoryEntry(
    person.name + ' · ' + (roles[person.role]?.[0] || person.role),
    person.email,
    !person.active ? 'Nonaktif' : person.mfa_enrolled ? 'Aktif' : 'Menunggu MFA'
  )));
}
function showStaffError(error) { byId('staff-list').textContent = error.message; }
byId('reload-staff').onclick = () => loadStaff().catch(showStaffError);
async function loadAudit() {
  const {logs} = await api('GET','/api/v1/platform/audit-logs');
  const list = byId('audit-list');
  list.replaceChildren(...logs.map(entry => directoryEntry(
    entry.action.replaceAll('_',' ') + ' · ' + entry.purpose,
    [new Date(entry.created_at).toLocaleString('id-ID'),entry.actor_role,entry.actor_user_id,entry.merchant_id].filter(Boolean).join(' · '),
    {verified:'Terverifikasi',failed:'Tidak valid',legacy_unsigned:'Tanpa tanda tangan'}[entry.integrity]
  )));
  if (!logs.length) list.textContent = 'Belum ada akses tercatat.';
}
byId('reload-audit').onclick = () => loadAudit().catch(error => { byId('audit-list').textContent = error.message; });
