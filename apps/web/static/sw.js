// New System Pos Offline-First Service Worker
// Caches Business OS app shell assets only. NEVER caches /api/*, /mcp, or authenticated financial responses.

const SHELL_CACHE = 'new-system-pos-shell-v3';
const SHELL_ASSETS = [
  '/app',
  '/index.html',
  '/styles.css',
  '/manifest.webmanifest',
  '/pkg/karsa_web.js',
  '/pkg/karsa_web_bg.wasm'
];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(SHELL_CACHE).then((cache) => cache.addAll(SHELL_ASSETS)).then(() => self.skipWaiting())
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== SHELL_CACHE).map((k) => caches.delete(k)))
    ).then(() => self.clients.claim())
  );
});

self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url);

  // Never intercept API, MCP, Studio, Admin, or non-GET requests
  if (
    event.request.method !== 'GET' ||
    url.pathname.startsWith('/api/') ||
    url.pathname.startsWith('/mcp') ||
    url.pathname.startsWith('/admin') ||
    url.pathname.startsWith('/studio')
  ) {
    return;
  }

  event.respondWith(
    fetch(event.request)
      .then((response) => {
        if (response && response.ok && url.origin === self.location.origin) {
          const clone = response.clone();
          caches.open(SHELL_CACHE).then((cache) => cache.put(event.request, clone));
        }
        return response;
      })
      .catch(async () => {
        const cached = await caches.match(event.request);
        if (cached) return cached;
        if (event.request.mode === 'navigate' && url.pathname.startsWith('/app')) {
          return caches.match('/index.html');
        }
        throw new Error('Offline and asset not cached');
      })
  );
});
