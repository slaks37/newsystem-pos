const portalLoaders = {
  platform: loadPlatform,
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
  status.textContent = 'Memuat ruang kerja…';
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
  byId('portal-account').hidden = false;
  void openPortalSection();
});
window.addEventListener('hashchange', openPortalSection);
byId('portal-retry').addEventListener('click', openPortalSection);
