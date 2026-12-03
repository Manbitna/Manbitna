// Offline register island (feature 004 T102; research R3, R5; <= 6 KB gzip, no library).
(() => {
  const DB = 'mb_registers_v1';
  const TTL_MS = 72 * 3600 * 1000;
  const uuid = () => (crypto.randomUUID ? crypto.randomUUID() : 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, (c) => {
    const r = (Math.random() * 16) | 0;
    return (c === 'x' ? r : (r & 3) | 8).toString(16);
  }));

  function openDb() {
    return new Promise((res, rej) => {
      const req = indexedDB.open(DB, 1);
      req.onupgradeneeded = () => {
        const db = req.result;
        if (!db.objectStoreNames.contains('marks')) db.createObjectStore('marks', { keyPath: 'key' });
        if (!db.objectStoreNames.contains('batches')) db.createObjectStore('batches', { keyPath: 'batch_id' });
      };
      req.onsuccess = () => res(req.result);
      req.onerror = () => rej(req.error);
    });
  }

  async function txStore(name, mode, fn) {
    const db = await openDb();
    return new Promise((res, rej) => {
      const tx = db.transaction(name, mode);
      const out = fn(tx.objectStore(name));
      tx.oncomplete = () => res(out && out.result !== undefined ? out.result : out);
      tx.onerror = () => rej(tx.error);
    });
  }

  async function allFrom(name) {
    const db = await openDb();
    return new Promise((res, rej) => {
      const req = db.transaction(name, 'readonly').objectStore(name).getAll();
      req.onsuccess = () => res(req.result || []);
      req.onerror = () => rej(req.error);
    });
  }

  // Register SW under /s/ scope and wire sign-out purge.
  if ('serviceWorker' in navigator) {
    navigator.serviceWorker.register('/sw.js', { scope: '/s/' }).catch(() => {});
  }
  document.addEventListener('submit', (e) => {
    const f = e.target;
    if (f && f.action && /\/sign-out\b/.test(f.action)) {
      if (navigator.serviceWorker && navigator.serviceWorker.controller) {
        navigator.serviceWorker.controller.postMessage({ type: 'signed-out' });
      }
      indexedDB.deleteDatabase(DB);
    }
  });

  // On "My registers", ask SW to cache today's & tomorrow's register pages.
  const listEl = document.querySelector('[data-mb-registers-list]');
  if (listEl && navigator.serviceWorker) {
    const urls = Array.from(listEl.querySelectorAll('a[data-prefetch-register]')).map((a) => a.href);
    if (urls.length) {
      navigator.serviceWorker.ready.then((reg) => {
        if (reg.active) reg.active.postMessage({ type: 'cache-registers', urls });
      }).catch(() => {});
    }
  }

  const root = document.querySelector('[data-mb-register]');
  if (!root) return;

  const sessionId = root.dataset.sessionId;
  const syncUrl = root.dataset.syncUrl;
  const corrUrl = root.dataset.corrUrl;
  let revision = Number(root.dataset.revision || '0');
  const tSaved = root.dataset.tSaved || 'محفوظ على هذا الهاتف';
  const tSending = root.dataset.tSending || 'جارٍ الإرسال…';
  const tSent = root.dataset.tSent || 'وصل إلى المدرسة';
  const tFailed = root.dataset.tFailed || 'تعذّر الإرسال';
  const tSubLocal = root.dataset.tSubLocal || 'أُرسل السجل من هذا الهاتف ولم تستلمه المدرسة بعد';
  const tConflict = root.dataset.tConflict || 'تغيّرت بعض العلامات على الخادم.';
  const tSubElsewhere = root.dataset.tSubElsewhere || 'أُرسل هذا السجل من جهاز آخر.';
  const tStale = root.dataset.tStale || 'توجد علامات غير مرسلة منذ أكثر من ٧٢ ساعة.';

  const inds = Array.from(document.querySelectorAll('[data-sync-indicator]'));
  const banner = document.querySelector('[data-register-banner]');
  const form = root.querySelector('form[data-register-form]');
  let flushTimer = null;
  let flushing = false;
  let lastMarkedRemaining = [];

  function setState(state, text) {
    inds.forEach((el) => {
      el.dataset.syncState = state;
      el.textContent = text;
    });
  }

  // 012 FR-028: the progress card follows every tap, offline too (cells, counts, what is left).
  const digits = root.dataset.digits === 'arab' ? (v) => String(v).replace(/\d/g, (d) => '٠١٢٣٤٥٦٧٨٩'[d]) : String;
  const KINDS = ['present', 'absent', 'late', 'excused'];
  function refresh() {
    const rows = root.querySelectorAll('[data-student-row]');
    const n = { present: 0, absent: 0, late: 0, excused: 0 };
    rows.forEach((r) => {
      const c = r.querySelector('input[type="radio"]:checked');
      if (c && c.value in n) n[c.value] += 1;
    });
    const marked = KINDS.reduce((a, k) => a + n[k], 0);
    const rest = rows.length - marked;
    root.querySelectorAll('[data-prog-marked]').forEach((e) => { e.textContent = digits(marked); });
    root.querySelectorAll('[data-prog-rest]').forEach((e) => {
      e.textContent = rest ? (root.dataset.tRest || '').replace('{n}', digits(rest)) : (root.dataset.tDone || '');
    });
    const cells = root.querySelectorAll('.att-cells i');
    let i = 0;
    KINDS.forEach((k) => { for (let j = 0; j < n[k] && i < cells.length; j += 1) cells[i++].dataset.kind = k; });
    for (; i < cells.length; i += 1) delete cells[i].dataset.kind;
    root.querySelectorAll('[data-prog-kind]').forEach((e) => {
      const c = n[e.dataset.progKind] || 0;
      e.hidden = !c;
      const t = e.querySelector('.chip > span');
      if (t) t.textContent = `${e.dataset.word} ${digits(c)}`;
    });
  }
  root.addEventListener('change', refresh);

  function showBanner(msg, kind = 'warn') {
    if (!banner) return;
    banner.hidden = false;
    banner.dataset.kind = kind;
    banner.textContent = msg;
  }

  async function saveLocalMark(studentId, mark) {
    const marked_at = new Date().toISOString();
    await txStore('marks', 'readwrite', (s) =>
      s.put({ key: `${sessionId}:${studentId}`, session_id: sessionId, student_id: studentId, mark, marked_at, op_id: uuid(), dirty: true })
    );
    setState('saved_local', tSaved);
  }

  async function sealBatch(submit) {
    const marks = (await allFrom('marks')).filter((m) => m.session_id === sessionId && m.dirty);
    if (!marks.length && !submit) return null;
    const ops = marks.map((m) => ({ op_id: m.op_id, student_id: m.student_id, mark: m.mark, marked_at: m.marked_at }));
    const studentIds = Array.from(root.querySelectorAll('[data-student-row]')).map((r) => r.dataset.studentId);
    const body = {
      batch_id: uuid(),
      base_revision: revision,
      ops,
      ...(submit ? { submit: { submitted_at: new Date().toISOString(), student_ids: studentIds } } : {}),
    };
    const batch = {
      batch_id: body.batch_id,
      session_id: sessionId,
      kind: 'marks',
      url: syncUrl,
      body,
      submit: !!submit,
      created_at: Date.now(),
      attempts: 0,
    };
    await txStore('batches', 'readwrite', (s) => s.put(batch));
    for (const m of marks) {
      await txStore('marks', 'readwrite', (s) => s.put({ ...m, dirty: false }));
    }
    return batch;
  }

  async function flush() {
    if (flushing) return;
    const batches = (await allFrom('batches'))
      .filter((b) => b.session_id === sessionId)
      .sort((a, b) => a.created_at - b.created_at);
    if (!batches.length) return;
    if (batches.some((b) => Date.now() - b.created_at > TTL_MS)) {
      showBanner(tStale, 'warn');
    }
    if (!navigator.onLine) {
      setState('saved_local', batches.some((b) => b.submit) ? tSubLocal : tSaved);
      return;
    }
    flushing = true;
    setState('sending', tSending);
    try {
      for (const b of batches) {
        const res = await fetch(b.url, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
          credentials: 'same-origin',
          body: JSON.stringify(b.body),
        });
        if (res.ok) {
          const data = await res.json();
          revision = data.register ? data.register.revision : revision;
          await txStore('batches', 'readwrite', (s) => s.delete(b.batch_id));
          if (data.conflicts && data.conflicts.length) {
            data.conflicts.forEach((c) => {
              const inp = root.querySelector(`input[name="mark_${c.student_id}"][value="${c.server_mark || ''}"]`);
              if (inp) inp.checked = true;
            });
            refresh();
            showBanner(tConflict, 'warn');
          }
          const hhmm = data.received_at ? new Date(data.received_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) : '';
          setState('sent', `${tSent} ${hhmm}`.trim());
          if (data.register && data.register.status === 'submitted') {
            root.dataset.status = 'submitted';
          }
        } else if (res.status === 409) {
          const prob = await res.json().catch(() => ({}));
          if (prob.code === 'register_submitted') {
            showBanner(tSubElsewhere, 'warn');
            await txStore('batches', 'readwrite', (s) => s.delete(b.batch_id));
          } else {
            showBanner(prob.title || tFailed, 'error');
            setState('failed', tFailed);
            break;
          }
        } else if (res.status === 422) {
          const prob = await res.json().catch(() => ({}));
          await txStore('batches', 'readwrite', (s) => s.delete(b.batch_id));
          showBanner(prob.title || tFailed, 'error');
          setState('failed', tFailed);
          break;
        } else {
          b.attempts += 1;
          await txStore('batches', 'readwrite', (s) => s.put(b));
          setState(b.attempts >= 3 ? 'failed' : 'saved_local', b.attempts >= 3 ? tFailed : (b.submit ? tSubLocal : tSaved));
          break;
        }
      }
    } catch {
      const pending = (await allFrom('batches')).filter((b) => b.session_id === sessionId);
      setState('saved_local', pending.some((b) => b.submit) ? tSubLocal : tSaved);
      if ('serviceWorker' in navigator && 'SyncManager' in window) {
        navigator.serviceWorker.ready.then((r) => r.sync.register('register-flush')).catch(() => {});
      }
    } finally {
      flushing = false;
    }
  }

  // Restore any queued local marks on top of the server-rendered DOM.
  allFrom('marks').then((all) => {
    const mine = all.filter((m) => m.session_id === sessionId);
    mine.forEach((m) => {
      const inp = root.querySelector(`input[name="mark_${m.student_id}"][value="${m.mark || ''}"]`);
      if (inp) inp.checked = true;
    });
    if (mine.some((m) => m.dirty)) setState('saved_local', tSaved);
    refresh();
  }).then(() => flush()).catch(() => {});

  // Capture each radio tap into IndexedDB first, then debounce sync.
  if (form) {
    form.addEventListener('change', (e) => {
      const el = e.target;
      if (!el || !el.name || !el.name.startsWith('mark_')) return;
      const studentId = el.name.slice(5);
      saveLocalMark(studentId, el.value || null).then(() => {
        clearTimeout(flushTimer);
        flushTimer = setTimeout(() => sealBatch(false).then(() => flush()), 600);
      });
    });

    form.addEventListener('submit', (e) => {
      e.preventDefault();
      clearTimeout(flushTimer);
      setState('saved_local', tSubLocal);
      sealBatch(true).then(() => flush());
    });
  }

  // "Mark remaining present" + undo.
  const btnRem = root.querySelector('[data-mark-remaining]');
  const btnUndo = root.querySelector('[data-undo-remaining]');
  if (btnRem) {
    btnRem.addEventListener('click', (e) => {
      e.preventDefault();
      lastMarkedRemaining = [];
      const tasks = [];
      root.querySelectorAll('[data-student-row]').forEach((row) => {
        const sid = row.dataset.studentId;
        if (!row.querySelector(`input[name="mark_${sid}"]:checked`)) {
          const present = row.querySelector(`input[name="mark_${sid}"][value="present"]`);
          if (present) {
            present.checked = true;
            lastMarkedRemaining.push(sid);
            tasks.push(saveLocalMark(sid, 'present'));
          }
        }
      });
      if (btnUndo && lastMarkedRemaining.length) btnUndo.hidden = false;
      refresh();
      Promise.all(tasks).then(() => sealBatch(false)).then(() => flush());
    });
  }
  if (btnUndo) {
    btnUndo.addEventListener('click', (e) => {
      e.preventDefault();
      const tasks = lastMarkedRemaining.map((sid) => {
        root.querySelectorAll(`input[name="mark_${sid}"]`).forEach((i) => { i.checked = false; });
        return saveLocalMark(sid, null);
      });
      lastMarkedRemaining = [];
      btnUndo.hidden = true;
      refresh();
      Promise.all(tasks).then(() => sealBatch(false)).then(() => flush());
    });
  }

  // Offline-capable correction form enhancement (posts JSON CorrectionRequest to corrUrl).
  document.querySelectorAll('form[data-correction-form]').forEach((cf) => {
    cf.addEventListener('submit', (e) => {
      if (!corrUrl || navigator.onLine) return; // Online: let normal form submit work.
      e.preventDefault();
      const fd = new FormData(cf);
      const batch = {
        batch_id: uuid(),
        session_id: sessionId,
        kind: 'corrections',
        url: corrUrl,
        body: {
          batch_id: uuid(),
          corrections: [{
            op_id: uuid(),
            student_id: String(fd.get('student_id') || ''),
            from_mark: fd.get('from_mark') || null,
            to_mark: String(fd.get('to_mark') || ''),
            reason: String(fd.get('reason') || ''),
            marked_at: new Date().toISOString(),
          }],
        },
        submit: false,
        created_at: Date.now(),
        attempts: 0,
      };
      txStore('batches', 'readwrite', (s) => s.put(batch)).then(() => setState('saved_local', tSaved));
    });
  });

  window.addEventListener('online', () => { sealBatch(false).then(() => flush()); });
  document.addEventListener('visibilitychange', () => { if (!document.hidden) flush(); });
  setInterval(() => { if (navigator.onLine) flush(); }, 30_000);
})();
