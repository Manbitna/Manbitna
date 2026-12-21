// Behaviour notes offline (feature 040 T018; FR-003), imported by static/sw/register.js. A note posted
// while offline is kept here (same client_note_id as the sheet made) and the browser goes back to the
// register row. It is replayed only once its register has no marks left to send, so a note never goes
// before the marks; a refusal at replay (an ended assignment) keeps the note with the server's reason.
const notePost = /^\/(?:s\/[^/]+\/)?(?:teacher|director)\/behaviour-notes$/;

function idb(name, version, upgrade) {
  return new Promise((ok, ko) => {
    const o = version ? indexedDB.open(name, version) : indexedDB.open(name);
    o.onupgradeneeded = () => (upgrade ? upgrade(o.result) : o.transaction.abort());
    o.onerror = () => ko(o.error);
    o.onsuccess = () => {
      o.result.onversionchange = () => o.result.close();
      ok(o.result);
    };
  });
}

async function bnStore(mode, fn) {
  const db = await idb('mb_behaviour_v1', 1, (d) => d.createObjectStore('notes', { keyPath: 'id' }));
  return new Promise((ok, ko) => {
    const tx = db.transaction('notes', mode);
    const r = fn(tx.objectStore('notes'));
    tx.oncomplete = () => { db.close(); ok(r?.result); };
    tx.onabort = () => { db.close(); ko(tx.error); };
  });
}

// Sessions whose register still has marks to send (static/js/register.js keeps them per `scope:session`).
async function busySessions() {
  const db = await idb('mb_registers_v1').catch(() => null);
  if (!db) return new Set();
  try {
    if (!db.objectStoreNames.contains('registers')) return new Set();
    const store = db.transaction('registers').objectStore('registers');
    const [keys, values] = await Promise.all([store.getAllKeys(), store.getAll()].map((r) => new Promise((ok) => {
      r.onsuccess = () => ok(r.result);
      r.onerror = () => ok([]);
    })));
    return new Set(keys.filter((k, i) => typeof k === 'string' && Object.keys(values[i]?.batches || {}).length).map((k) => k.split(':').pop()));
  } finally {
    db.close();
  }
}

async function bnFlush() {
  const notes = ((await bnStore('readonly', (s) => s.getAll())) || []).sort((a, b) => a.at - b.at);
  const busy = notes.length ? await busySessions() : new Set();
  for (const n of notes) {
    if (n.problem || busy.has(n.session)) continue;
    let res;
    try {
      res = await fetch(n.url, {
        method: 'POST', credentials: 'same-origin', redirect: 'manual',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded', 'X-Mb-Replay': '1' }, body: n.body,
      });
    } catch { break; }
    if (res.ok) {
      await bnStore('readwrite', (s) => s.delete(n.id));
    } else if (res.status >= 400 && res.status < 500 && ![401, 408, 429].includes(res.status)) {
      const data = await res.json().catch(() => ({}));
      await bnStore('readwrite', (s) => s.put({ ...n, problem: data.message || String(res.status) }));
    } else {
      break;
    }
  }
  const left = ((await bnStore('readonly', (s) => s.getAll())) || []).map(({ session, students, problem }) => ({ session, students, problem }));
  for (const c of await self.clients.matchAll({ type: 'window' })) c.postMessage({ type: 'behaviour-changed', notes: left });
}

self.addEventListener('fetch', (e) => {
  const req = e.request;
  const url = new URL(req.url);
  if (req.method !== 'POST' || url.origin !== self.location.origin || !notePost.test(url.pathname)) return;
  e.respondWith((async () => {
    const body = await req.clone().text();
    try {
      return await fetch(req);
    } catch {
      const form = new URLSearchParams(body);
      const pupils = form.getAll('pupil');
      if (!pupils.length || !form.get('audience')) return Response.error();
      const students = pupils.map((p) => p.split(':')[0]);
      await bnStore('readwrite', (s) => s.put({
        id: pupils.join(','), url: url.href, body, session: form.get('session') || '', students, at: Date.now(), problem: null,
      }));
      let back = new URL(url.searchParams.get('ret') || url.pathname, url.origin);
      if (back.origin !== url.origin) back = new URL(url.pathname, url.origin);
      return Response.redirect(`${back.href}#bn-note-${students[0]}`, 303);
    }
  })());
});

self.addEventListener('message', (e) => {
  if (e.data?.type === 'behaviour-flush') e.waitUntil(bnFlush().catch(() => {}));
});

self.addEventListener('sync', (e) => {
  // The marks go first (register.js); the notes follow on the next flush the page asks for.
  if (e.tag === 'register-flush') e.waitUntil(bnFlush().catch(() => {}));
});
