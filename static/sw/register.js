// Offline register service worker module (feature 004 T103; research R5; <= 3 KB gzip).
const SHELL_CACHE = 'mb-shell-v2';
const REG_CACHE = 'registers-v2';
const LEGACY_REG_CACHE = 'registers-v1';
const TTL_MS = 72 * 3600 * 1000;
const SHELL_URLS = ['/css/tokens.css', '/css/base.css', '/css/components.css', '/js/register.js'];
const CONTEXT = new URL('/_register-cache-context', self.location.origin).href;
const registerPage = /^\/(?:s\/[^/]+\/)?teacher\/(registers|sessions\/[^/]+\/register)$/;
const sessionChange = /^\/(?:account\/sign-out(?:-all)?|sign-in\/code|i\/[^/]+|demo\/(?:enter|role|start-over))$/;
let sessionChanges = Promise.resolve();
importScripts('/sw/behaviour.js'); // 040: offline behaviour notes
self.addEventListener('install', (e) => {
  e.waitUntil(self.skipWaiting());
});

self.addEventListener('activate', (e) => {
  e.waitUntil(Promise.allSettled([
    caches.delete(LEGACY_REG_CACHE),
    evictExpired(),
    caches.open(SHELL_CACHE).then(c => c.addAll(SHELL_URLS)),
  ]).then(() => self.clients.claim()));
});

async function evictExpired() {
  const c = await caches.open(REG_CACHE);
  const keys = await c.keys();
  const now = Date.now();
  const context = await cacheContext(c);
  await Promise.all(keys.map(async (req) => {
    if (req.url === CONTEXT) return;
    if (!usable(await c.match(req), now, context)) await c.delete(req);
  }));
}

async function cacheContext(cache) {
  const marker = await cache.match(CONTEXT);
  return marker ? marker.text() : 'initial';
}

function usable(res, now, context) {
  const cachedAt = Number(res?.headers.get('X-Mb-Cached-At'));
  const until = Number(res?.headers.get('X-Mb-Cached-Until'));
  return cachedAt > 0 && cachedAt <= now && now < until
    && now < Number(res.headers.get('X-Mb-Register-Offline-Until'))
    && res.headers.get('X-Mb-Cache-Context') === context;
}

async function updatePrivateCache(cache, key, res, context, started) {
  if (context.startsWith('pending:') || await cacheContext(cache) !== context || res.status >= 500) return;
  const issued = Number(res.headers.get('X-Mb-Register-Offline-At'));
  const expires = Number(res.headers.get('X-Mb-Register-Offline-Until'));
  // Use only time the server granted, measured from the start of this fetch; never extend it on receipt.
  const until = Math.min(expires, started + Math.min(TTL_MS, expires - issued));
  const cachedAt = Date.now();
  if (!res.ok || res.redirected || !res.headers.has('X-Mb-Register-Scope')
      || !Number.isSafeInteger(issued) || !Number.isSafeInteger(expires) || issued <= 0
      || started > cachedAt || !(cachedAt < until)) {
    await cache.delete(key);
    return;
  }
  const headers = new Headers(res.headers);
  headers.set('X-Mb-Cached-At', String(cachedAt));
  headers.set('X-Mb-Cached-Until', String(until));
  headers.set('X-Mb-Cache-Context', context);
  const body = await res.clone().arrayBuffer();
  if (await cacheContext(cache) === context) {
    await cache.put(key, new Response(body, { status: res.status, statusText: res.statusText, headers }));
  }
}

self.addEventListener('fetch', (e) => {
  const req = e.request;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  if (req.method === 'POST' && sessionChange.test(url.pathname)) {
    const change = sessionChanges.then(async () => {
      // Session cookies are HttpOnly. Move the private HTML to an unreachable cache context
      // before a session may change, without clearing shell assets or unacknowledged edits.
      const cache = await caches.open(REG_CACHE).catch(() => null);
      const context = crypto.randomUUID();
      if (cache) await cache.put(CONTEXT, new Response(`pending:${context}`)).catch(() => {});
      let net;
      try {
        net = await fetch(req);
      } finally {
        if (cache) await cache.put(CONTEXT, new Response(context)).catch(() => {});
      }
      const signedOut = url.pathname.startsWith('/account/sign-out');
      if (net.type === 'opaqueredirect' || net.redirected || net.status === 303 || (signedOut && net.ok)) {
        await Promise.allSettled([evictExpired(), caches.delete(LEGACY_REG_CACHE)]);
        const clients = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
        for (const client of clients) client.postMessage({ type: 'register-context-ended', signedOut });
      }
      return net;
    });
    sessionChanges = change.catch(() => {});
    e.respondWith(change);
    return;
  }
  if (req.method !== 'GET') return;
  if (registerPage.test(url.pathname)) {
    e.respondWith((async () => {
      const cache = await caches.open(REG_CACHE).catch(() => null);
      if (!cache) return fetch(req);
      const context = await cacheContext(cache);
      const key = url.origin + url.pathname;
      const started = Date.now();
      let net;
      try {
        net = await fetch(req);
      } catch {
        const hit = await cache.match(key);
        if (usable(hit, Date.now(), await cacheContext(cache))) return hit;
        if (hit) await cache.delete(key).catch(() => {});
        return Response.error();
      }
      await updatePrivateCache(cache, key, net, context, started).catch(() => {});
      return net;
    })());
    return;
  }

  if (SHELL_URLS.includes(url.pathname)) {
    e.respondWith((async () => {
      const cache = await caches.open(SHELL_CACHE).catch(() => null);
      try {
        const net = await fetch(req);
        if (net.ok) await cache?.put(req, net.clone()).catch(() => {});
        return net;
      } catch {
        return await cache?.match(req) || Response.error();
      }
    })());
  }
});

self.addEventListener('message', (e) => {
  const msg = e.data || {};
  if (msg.type === 'cache-registers' && Array.isArray(msg.urls)) {
    e.waitUntil((async () => {
      await evictExpired();
      const cache = await caches.open(REG_CACHE);
      const context = await cacheContext(cache);
      for (const u of msg.urls.slice(0, 20)) {
        try {
          const url = new URL(u);
          if (url.origin !== self.location.origin || !registerPage.test(url.pathname)) continue;
          const started = Date.now();
          const res = await fetch(url, { credentials: 'same-origin' });
          await updatePrivateCache(cache, url.origin + url.pathname, res, context, started);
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
