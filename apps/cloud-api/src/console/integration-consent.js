const $ = (id) => document.getElementById(id);
const parameters = new URL(location.href).searchParams;
const keys = ['client_id', 'redirect_uri', 'response_type', 'code_challenge', 'code_challenge_method', 'scope', 'state'];
const request = Object.fromEntries(keys.map((key) => [key, parameters.get(key)]));
const labels = {
  'sales:read': 'Membaca transaksi penjualan',
  'products:read': 'Membaca katalog produk',
  'products:write': 'Menambahkan produk',
  'inventory:read': 'Membaca saldo dan mutasi stok',
  'finance:read': 'Membaca jurnal keuangan',
  'reports:read': 'Membaca ringkasan penjualan dan laba',
  'webhooks:manage': 'Mengatur pengiriman webhook cabang',
};
const scopes = request.scope?.trim().split(/\s+/) ?? [];
let token;
let callback;

async function json(path, options = {}) {
  const response = await fetch(path, {
    ...options, cache: 'no-store', redirect: 'error',
    headers: {
      ...(options.body && { 'Content-Type': 'application/json' }),
      ...(token && { Authorization: 'Bearer ' + token }),
    },
  });
  const result = await response.json();
  if (!response.ok) throw new Error(result.message || 'Permintaan tidak dapat diproses.');
  return result;
}
function error(message) {
  $('consent-error').textContent = message;
  $('consent-error').classList.remove('hidden');
}
function redirect(values) {
  const url = new URL(callback);
  for (const [key, value] of Object.entries(values)) url.searchParams.set(key, value);
  url.searchParams.set('state', request.state);
  location.replace(url.href);
}

if (keys.some((key) => parameters.getAll(key).length !== 1 || !request[key])
  || request.response_type !== 'code' || request.code_challenge_method !== 'S256'
  || !/^[A-Za-z0-9_-]{43}$/.test(request.code_challenge)
  || !/^[\s\S]{16,256}$/.test(request.state) || scopes.some((scope) => !Object.hasOwn(labels, scope))) {
  $('sign-in').classList.add('hidden');
  error('Permintaan aplikasi tidak valid. Kembali ke aplikasi yang ingin dihubungkan.');
} else {
  $('sign-in').addEventListener('submit', async (event) => {
    event.preventDefault();
    $('sign-in-button').disabled = true;
    $('consent-error').classList.add('hidden');
    try {
      token = undefined;
      const account = await json('/api/v1/auth/login', {
        method: 'POST',
        body: JSON.stringify({ email: $('email').value, password: $('password').value, device_name: 'Izin Integrasi Web' }),
      });
      $('password').value = '';
      token = account.token;
      const app = await json('/api/v1/integrations/apps/' + encodeURIComponent(request.client_id));
      if (app.redirect_uri !== request.redirect_uri || scopes.some((scope) => !app.allowed_scopes.split(' ').includes(scope))) {
        throw new Error('Alamat kembali atau izin tidak sesuai dengan pendaftaran aplikasi.');
      }
      callback = app.redirect_uri;
      $('app-name').textContent = app.display_name;
      $('outlet').textContent = 'Cabang: ' + account.outlet_name;
      $('callback').textContent = 'Alamat kembali: ' + callback;
      $('scopes').replaceChildren(...[...new Set(scopes)].map((scope) => {
        const item = document.createElement('li');
        item.textContent = labels[scope];
        return item;
      }));
      $('sign-in').reset();
      $('sign-in').classList.add('hidden');
      $('instructions').classList.add('hidden');
      $('review').classList.remove('hidden');
    } catch (reason) {
      error(reason.message);
      token = undefined;
    } finally {
      $('sign-in-button').disabled = false;
    }
  });

  $('approve').addEventListener('click', async () => {
    $('approve').disabled = true;
    $('deny').disabled = true;
    $('consent-error').classList.add('hidden');
    try {
      const result = await json('/api/v1/integrations/oauth/authorize',
        { method: 'POST', body: JSON.stringify(request) });
      if (result.redirect_uri !== callback || result.state !== request.state) {
        throw new Error('Persetujuan tidak sesuai dengan permintaan semula.');
      }
      redirect({ code: result.code });
    } catch (reason) {
      error(reason.message);
      $('approve').disabled = false;
      $('deny').disabled = false;
    }
  });
  $('deny').addEventListener('click', () => redirect({ error: 'access_denied' }));
}
