// New System POS Offline-First Service Worker
// Caches Business OS app shell assets only. NEVER caches /api/*, /mcp, or authenticated financial responses.

const SHELL_CACHE = 'new-system-pos-shell-v10';
const SHELL_ASSETS = [
  '/app',
  '/index.html',
  '/styles.css',
  '/site/pos-storage.js',
  '/site/coach.js', '/site/thermal-sdk.js', '/site/operations.js',
  '/manifest.webmanifest',
  '/pkg/newsystem_pos_web.js',
  '/pkg/newsystem_pos_web_bg.wasm'
];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(SHELL_CACHE).then((cache) => cache.addAll(SHELL_ASSETS)).then(() => self.skipWaiting())
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k.startsWith('new-system-pos-shell-') && k !== SHELL_CACHE).map((k) => caches.delete(k)))
    ).then(() => self.clients.claim())
  );
});

self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url);

  // Only the app shell and its static assets are eligible for Cache Storage.
  const appNavigation = event.request.mode === 'navigate'
    && (url.pathname === '/app' || url.pathname.startsWith('/app/'));
  if (event.request.method !== 'GET' || url.origin !== self.location.origin
    || event.request.headers.has('Authorization')
    || !(appNavigation || SHELL_ASSETS.includes(url.pathname))) {
    return;
  }

  event.respondWith(
    fetch(event.request)
      .then((response) => {
        if (response.ok && !/no-store|private/i.test(response.headers.get('Cache-Control') || '')) {
          const clone = response.clone();
          caches.open(SHELL_CACHE).then((cache) => cache.put(event.request, clone));
        }
        return response;
      })
      .catch(async () => {
        const cache = await caches.open(SHELL_CACHE);
        const cached = await cache.match(event.request);
        if (cached) return cached;
        if (event.request.mode === 'navigate' && url.pathname.startsWith('/app')) {
          return cache.match('/index.html');
        }
        throw new Error('Offline and asset not cached');
      })
  );
});
