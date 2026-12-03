// Offline register service worker module (feature 004 T103; research R5; <= 3 KB gzip).
const SHELL_CACHE = 'mb-shell-v2';
const REG_CACHE = 'registers-v1';
const TTL_MS = 72 * 3600 * 1000;
const SHELL_URLS = ['/css/tokens.css', '/css/base.css', '/css/components.css', '/js/register.js'];

self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(SHELL_CACHE).then((c) => c.addAll(SHELL_URLS).catch(() => {})).then(() => self.skipWaiting()));
});

self.addEventListener('activate', (e) => {
  // Older shell caches would keep serving the previous CSS and script: drop them.
  e.waitUntil(caches.keys().then((names) => Promise.all(
    names.filter((n) => n.startsWith('mb-shell-') && n !== SHELL_CACHE).map((n) => caches.delete(n)),
  )).catch(() => {}));
  evictExpired().catch(() => {});
});

async function evictExpired() {
  const c = await caches.open(REG_CACHE);
  const keys = await c.keys();
  const now = Date.now();
  await Promise.all(keys.map(async (req) => {
    const res = await c.match(req);
    const ts = Number(res && res.headers.get('X-Mb-Cached-At') || '0');
    if (ts && now - ts > TTL_MS) await c.delete(req);
  }));
}

async function putStamped(cache, req, res) {
  const headers = new Headers(res.headers);
  headers.set('X-Mb-Cached-At', String(Date.now()));
  const body = await res.clone().arrayBuffer();
  await cache.put(req, new Response(body, { status: res.status, statusText: res.statusText, headers }));
}

self.addEventListener('fetch', (e) => {
  const req = e.request;
  if (req.method !== 'GET') return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  if (/^\/s\/[^/]+\/teacher\/(registers|sessions\/[^/]+\/register)$/.test(url.pathname)) {
    e.respondWith((async () => {
      const cache = await caches.open(REG_CACHE);
      try {
        const net = await fetch(req);
        if (net.ok) await putStamped(cache, req, net);
        return net;
      } catch {
        const hit = await cache.match(req);
        if (hit) return hit;
        return new Response('Offline', { status: 503 });
      }
    })());
    return;
  }

  if (SHELL_URLS.includes(url.pathname)) {
    e.respondWith(caches.open(SHELL_CACHE).then((c) => c.match(req)).then((hit) => hit || fetch(req)));
  }
});

self.addEventListener('message', (e) => {
  const msg = e.data || {};
  if (msg.type === 'signed-out') {
    e.waitUntil(caches.delete(REG_CACHE));
  } else if (msg.type === 'cache-registers' && Array.isArray(msg.urls)) {
    e.waitUntil((async () => {
      await evictExpired();
      const cache = await caches.open(REG_CACHE);
      for (const u of msg.urls.slice(0, 20)) {
        try {
          const res = await fetch(u, { credentials: 'same-origin' });
          if (res.ok) await putStamped(cache, new Request(u), res);
        } catch {}
      }
    })());
  }
});

self.addEventListener('sync', (e) => {
  if (e.tag === 'register-flush') {
    e.waitUntil(self.clients.matchAll({ type: 'window' }).then((clients) => {
      clients.forEach((c) => c.postMessage({ type: 'register-flush' }));
    }));
  }
});
