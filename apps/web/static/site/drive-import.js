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

  window.preparePosDrive = () => {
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

  window.pickPosDriveNames = (limit) => new Promise((resolve, reject) => {
    if (!settings) {
      reject(new Error('Siapkan Google Drive terlebih dahulu.'));
      return;
    }
    const pickerApi = window.google.picker;
    const tokenClient = window.google.accounts.oauth2.initTokenClient({
      client_id: settings.client_id,
      scope: 'https://www.googleapis.com/auth/drive.file',
      include_granted_scopes: false,
      error_callback: () => reject(new Error('Jendela persetujuan Google Drive ditutup atau diblokir.')),
      callback: (token) => {
        if (token.error || !token.access_token) {
          reject(new Error('Akses ke Google Drive tidak diberikan.'));
          return;
        }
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
            .setOAuthToken(token.access_token)
            .enableFeature(pickerApi.Feature.MULTISELECT_ENABLED)
            .setMaxItems(limit)
            .setSelectableMimeTypes(mimeTypes)
            .setCallback((result) => {
              if (result.action === pickerApi.Action.CANCEL) resolve([]);
              if (result.action === pickerApi.Action.PICKED) {
                const names = (result.docs || [])
                  .filter((file) => mimeTypes.split(',').includes(file.mimeType) && typeof file.name === 'string')
                  .slice(0, limit)
                  .map((file) => file.name);
                resolve(names);
              }
              if (result.action === pickerApi.Action.ERROR || result.action === 'error') {
                reject(new Error('Google Picker tidak dapat membuka pilihan foto.'));
              }
            })
            .build()
            .setVisible(true);
        } catch {
          reject(new Error('Google Picker tidak dapat dibuka.'));
        }
      },
    });
    tokenClient.requestAccessToken({ prompt: '' });
  });
})();
