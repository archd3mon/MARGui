/* Marg Lite Service Worker — versioned cache for app shell + binary transit data */
const CACHE_NAME = 'marg-lite-v1';

const APP_SHELL = ['./', './index.html', './manifest.webmanifest', './icons/icon.svg'];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) => cache.addAll(APP_SHELL)).then(() => self.skipWaiting())
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k)))
      )
      .then(() => self.clients.claim())
  );
});

self.addEventListener('fetch', (event) => {
  const req = event.request;
  if (req.method !== 'GET') return;

  const url = new URL(req.url);
  // Never cache external map tiles permanently inside the app version cache
  if (url.origin !== self.location.origin) return;

  // Content-hashed binaries, WASM, JS, CSS -> cache-first
  const isVersionedAsset =
    /\.[0-9a-f]{8}\.(bin|wasm|js|css)$/i.test(url.pathname) ||
    url.pathname.includes('/assets/') ||
    url.pathname.endsWith('.wasm') ||
    url.pathname.endsWith('.bin');

  if (isVersionedAsset) {
    event.respondWith(
      caches.open(CACHE_NAME).then(async (cache) => {
        const hit = await cache.match(req);
        if (hit) return hit;
        const res = await fetch(req);
        if (res.ok) cache.put(req, res.clone());
        return res;
      })
    );
    return;
  }

  // meta.json / HTML -> network-first with cache fallback for offline use
  event.respondWith(
    fetch(req)
      .then((res) => {
        if (res.ok) {
          const copy = res.clone();
          caches.open(CACHE_NAME).then((cache) => cache.put(req, copy));
        }
        return res;
      })
      .catch(() => caches.match(req))
  );
});
