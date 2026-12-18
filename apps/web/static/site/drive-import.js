(() => {
  const mimeTypes = 'image/jpeg,image/png,image/webp';
  let settings;
  let preparation;

  function loadScript(url) {
    return new Promise((resolve, reject) => {
      const tag = document.createElement('script');
      tag.src = url;
      tag.async = true;
      tag.onload = resolve;
      tag.onerror = () => {
        tag.remove();
        reject(new Error('Google Drive gagal dimuat.'));
      };
      document.head.append(tag);
    });
  }

  let accountKey;
  let access;
  let generation = 0;
  let choose = false;

  window.resetPosDrive = async (value) => {
    const switchAccount = value === true;
    const key = typeof value === 'string' ? 'pos.drive.account.' + value : accountKey;
    generation++;
    access = null;
    choose = !!switchAccount;
    try { if (key) localStorage.removeItem(key); } catch {}
    if (!switchAccount) accountKey = null;
  };

  async function rememberAccount(token, current) {
    try {
      const response = await fetch('https://www.googleapis.com/drive/v3/about?fields=user(emailAddress)', {
        headers: { Authorization: 'Bearer ' + token }, cache: 'no-store', redirect: 'error',
      });
      if (!response.ok) return;
      const email = (await response.json()).user?.emailAddress;
      if (current === generation && accountKey && typeof email === 'string' && email.includes('@')) {
        localStorage.setItem(accountKey, email);
      }
    } catch { /* Picker also works when browser storage or account lookup is unavailable. */ }
  }

  window.preparePosDrive = (scope) => {
    const key = scope ? 'pos.drive.account.' + scope : null;
    if (key !== accountKey) {
      generation++;
      access = null;
      choose = false;
      accountKey = key;
    }
    if (!preparation) {
      preparation = (async () => {
        const response = await fetch('/api/v1/public/catalog-drive/config');
        if (response.status === 404) {
          preparation = null;
          return false;
        }
        if (!response.ok) throw new Error('Pengaturan Google Drive tidak tersedia.');
        const config = await response.json();
        await Promise.all([
          window.gapi ? null : loadScript('https://apis.google.com/js/api.js'),
          window.google?.accounts?.oauth2 ? null : loadScript('https://accounts.google.com/gsi/client'),
        ]);
        await new Promise((resolve, reject) => window.gapi.load('picker', {
          callback: resolve,
          timeout: 15000,
          ontimeout: () => reject(new Error('Google Picker tidak merespons.')),
          onerror: () => reject(new Error('Google Picker tidak dapat dimuat.')),
        }));
        settings = config;
        return true;
      })().catch((error) => {
        preparation = null;
        throw error;
      });
    }
    return preparation;
  };

  window.pickPosDrivePhotos = (limit) => new Promise((resolve, reject) => {
    if (!settings) {
      reject(new Error('Siapkan Google Drive terlebih dahulu.'));
      return;
    }
    const pickerApi = window.google.picker;
    const current = generation;
    function openPicker(token) {
      try {
        const view = new pickerApi.DocsView(pickerApi.ViewId.DOCS)
          .setIncludeFolders(true)
          .setMimeTypes(mimeTypes)
          .setMode(pickerApi.DocsViewMode.LIST);
        new pickerApi.PickerBuilder()
          .addView(view)
          .setDeveloperKey(settings.api_key)
          .setAppId(settings.project_number)
          .setOrigin(location.origin)
          .setLocale('id')
          .setOAuthToken(token)
          .enableFeature(pickerApi.Feature.MULTISELECT_ENABLED)
          .setMaxItems(limit)
          .setSelectableMimeTypes(mimeTypes)
          .setCallback((result) => {
            if (current !== generation) return resolve([]);
            if (result.action === pickerApi.Action.CANCEL) resolve([]);
            if (result.action === pickerApi.Action.PICKED) {
              const photos = (result.docs || [])
                .filter((file) => mimeTypes.split(',').includes(file.mimeType) && typeof file.name === 'string')
                .slice(0, limit)
                .map(file => async () => {
                  if (generation !== current || !/^[a-zA-Z0-9_-]+$/.test(file.id || '')) throw new Error();
                  const response = await fetch('https://www.googleapis.com/drive/v3/files/' + file.id + '?alt=media', {
                    headers: {Authorization: 'Bearer ' + token}, cache: 'no-store',
                  });
                  if (response.status === 401) access = null;
                  if (!response.ok || Number(response.headers.get('content-length')) > 16000000) throw new Error();
                  const blob = await response.blob();
                  if (generation !== current || blob.size > 16000000) throw new Error();
                  return new File([blob], file.name, {type:file.mimeType});
                });
              resolve(photos);
            }
            if (result.action === pickerApi.Action.ERROR || result.action === 'error') {
              access = null;
              reject(new Error('Google Picker tidak dapat membuka pilihan foto.'));
            }
          })
          .build()
          .setVisible(true);
      } catch {
        reject(new Error('Google Picker tidak dapat dibuka.'));
      }
    }
    if (access && Date.now() < access.until) {
      openPicker(access.token);
      return;
    }
    access = null;
    let hint;
    try { if (accountKey && !choose) hint = localStorage.getItem(accountKey); } catch {}
    const tokenClient = window.google.accounts.oauth2.initTokenClient({
      ...(hint ? { login_hint: hint } : {}),
      client_id: settings.client_id,
      scope: 'https://www.googleapis.com/auth/drive.file',
      include_granted_scopes: false,
      error_callback: () => reject(new Error('Jendela persetujuan Google Drive ditutup atau diblokir.')),
      callback: (token) => {
        if (current !== generation) return resolve([]);
        if (token.error || !token.access_token) {
          reject(new Error('Akses ke Google Drive tidak diberikan.'));
          return;
        }
        choose = false;
        const seconds = Number(token.expires_in);
        if (accountKey && Number.isFinite(seconds) && seconds > 60) {
          access = { token: token.access_token, until: Date.now() + (seconds - 60) * 1000 };
        }
        if (accountKey) void rememberAccount(token.access_token, current);
        openPicker(token.access_token);
      },
    });
    tokenClient.requestAccessToken({ prompt: choose ? 'select_account' : '' });
  });
})();
