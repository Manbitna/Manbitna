(() => {
  const TTL = 72 * 3600 * 1000;
  const list = document.querySelector('[data-mb-registers-list]');
  const root = document.querySelector('[data-mb-register]');
  const sw = navigator.serviceWorker;
  if (sw && (list || root?.dataset.syncUrl)) {
    sw.register('/sw.js').then(async () => {
      // Keep any push subscription on the existing scope.
      const old = await sw.getRegistration('/s/');
      if (old?.scope === `${location.origin}/s/`) await sw.register('/sw.js', { scope: '/s/' });
      if (list) (await sw.ready).active?.postMessage({
        type: 'cache-registers', urls: list.dataset.mbRegistersList.split(' ').filter(Boolean).map(u => new URL(u, location).href),
      });
    }).catch(() => {});
  }
  if (!root?.dataset.queueScope) return;

  const d = root.dataset;
  const scope = d.queueScope;
  const sessionId = d.sessionId;
  const queueKey = `${scope}:${sessionId}`;
  const form = root.querySelector('[data-register-form]');
  const rows = new Map(Array.from(root.querySelectorAll('[data-student-row]'), (row) => [row.dataset.studentId, row]));
  const corrections = new Map(Array.from(root.querySelectorAll('[data-correction-form]'), (el) => [el.elements.student_id.value, el]));
  const banner = root.querySelector('[data-register-banner]');
  const KINDS = ['present', 'absent', 'late', 'excused'];
  const pendingWrites = new Map();
  // 004 FR-026: the marks this page has shown as the school's. A change names the one it replaces.
  const shown = new Map(Array.from(rows, ([id, row]) => [id, row.querySelector('input:checked')?.value || null]));
  let submitIntent, reviewHref;
  let revision = Number(d.revision || 0);
  let timer;
  let sending, again, retry, ended;
  let bulk = [];
  let conflict = '';
  let cacheStale;
  let matching = '';
  let receipt;
  let storageProblem;
  let dbPromise;

  function uuid() {
    const time = Date.now().toString(16).padStart(12, '0');
    return `${time.slice(0, 8)}-${time.slice(8)}-7${crypto.randomUUID().slice(15)}`;
  }

  function openDb() {
    return new Promise((resolve, reject) => {
      const req = indexedDB.open('mb_registers_v1', 2);
      let blocked;
      req.onblocked = () => { blocked = true; reject(); };
      req.onerror = reject;
      req.onupgradeneeded = () => {
        // Keep legacy payloads isolated; record only their presence.
        const store = req.result.createObjectStore('registers');
        for (const name of ['marks', 'batches']) {
          if (!req.result.objectStoreNames.contains(name)) continue;
          req.transaction.objectStore(name).count().onsuccess = ({ target }) => {
            if (target.result) store.put(true, 'legacy');
          };
        }
      };
      req.onsuccess = () => {
        const db = req.result;
        if (blocked) return db.close();
        db.onversionchange = () => db.close();
        db.transaction('registers').objectStore('registers').get('legacy').onsuccess = ({ target }) => {
          if (target.result) root.querySelector('[data-register-legacy]').hidden = false;
        };
        resolve(db);
      };
    });
  }

  async function queue(change, mode = 'readwrite') {
    dbPromise ||= openDb().catch((err) => { dbPromise = undefined; throw err; });
    const db = await dbPromise;
    return new Promise((resolve, reject) => {
      const tx = db.transaction('registers', mode);
      const store = tx.objectStore('registers');
      let result;
      store.get(queueKey).onsuccess = ({ target }) => {
        const q = target.result || { marks: {}, batches: {} };
        try {
          result = change(q);
          if (mode === 'readwrite') store.put(q, queueKey);
        } catch (error) {
          reject(error);
          tx.abort();
        }
      };
      tx.oncomplete = () => resolve(result);
      tx.onabort = () => reject(tx.error);
    });
  }

  function batch(kind, body) {
    return { batch_id: body.batch_id, kind, body, created_at: Date.now(), attempts: 0 };
  }

  function setState(state, text) {
    root.querySelectorAll('[data-sync-indicator]').forEach((el) => {
      el.dataset.syncState = state;
      el.textContent = text;
    });
  }

  function showFeedback(panel, text, actions) {
    const message = panel.querySelector('[data-register-message]');
    message.textContent = text;
    for (const button of panel.querySelectorAll('[data-register-action]')) {
      button.hidden = !actions[button.dataset.registerAction];
    }
    return message;
  }

  function showBanner(text, actions = {}) {
    if (!banner) return;
    banner.hidden = !text;
    banner.dataset.kind = actions.error ? 'error' : 'warning';
    showFeedback(banner, text, actions);
  }

  const names = (pupils) => pupils.map((p) => `\u2068${p.name}\u2069`).join(', ');
  const digits = d.digits === 'arab' ? (v) => String(v).replace(/\d/g, (n) => String.fromCharCode(1632 + +n)) : String;
  const radios = (id) => rows.get(id)?.querySelectorAll('input[type="radio"]') || [];
  function setMark(id, mark) {
    radios(id).forEach((el) => { el.checked = el.value === mark; });
  }
  function refresh() {
    if (!form) return; // A submitted register already has the school's counts and effective marks.
    const counts = {};
    for (const row of rows.values()) {
      const mark = row.querySelector('input:checked')?.value;
      if (mark) counts[mark] = (counts[mark] || 0) + 1;
    }
    const marked = KINDS.reduce((n, k) => n + (counts[k] || 0), 0);
    const rest = rows.size - marked;
    root.querySelectorAll('[data-prog-marked], [data-count-marked]').forEach((e) => { e.textContent = digits(marked); });
    root.querySelectorAll('[data-count-rest]').forEach((e) => { e.textContent = digits(rest); });
    root.querySelectorAll('[data-untouched]').forEach((e) => { e.hidden = marked > 0; });
    root.querySelectorAll('[data-prog-rest]').forEach((e) => {
      e.textContent = rest ? d.tRest.replace('{n}', digits(rest)) : d.tDone;
    });
    const cells = root.querySelectorAll('.att-cells i');
    let i = 0;
    for (const kind of KINDS) for (let n = 0; n < counts[kind]; n++) cells[i++].dataset.kind = kind;
    for (; i < cells.length; i++) delete cells[i].dataset.kind;
    root.querySelectorAll('[data-prog-kind]').forEach((el) => {
      const count = counts[el.dataset.progKind];
      el.hidden = !count;
      el.querySelector('.chip > span').textContent = `${el.dataset.word} ${digits(count)}`;
    });
  }

  function localChange(id, mark) {
    const waiting = pendingWrites.get(id);
    pendingWrites.set(id, {
      student_id: id, from_mark: waiting ? waiting.from_mark : shown.get(id) ?? null,
      mark, marked_at: new Date().toISOString(), op_id: uuid(),
    });
  }

  async function storeChanges() {
    const writes = [...pendingWrites.values()];
    const intent = submitIntent;
    if (!writes.length && !intent) return;
    await queue(({ marks, batches }) => {
      if (['roster_incomplete', 'batch_id_reused', 'validation_failed'].includes(batches.marks?.problem?.code)) {
        // The school never received that batch: a newer tap replaces what its older op was replacing.
        for (const op of batches.marks.body.ops) if (marks[op.student_id]) marks[op.student_id].from_mark = op.from_mark ?? null;
        delete batches.marks;
      }
      for (const mark of writes) {
        const id = mark.student_id;
        const sealed = batches.marks?.body.ops.find((op) => op.student_id === id);
        const waiting = marks[id];
        if (waiting && !waiting.rejected && waiting.op_id !== sealed?.op_id) mark.from_mark = waiting.from_mark ?? null;
        else if (sealed) mark.from_mark = sealed.mark;
        marks[id] = mark;
      }
      if (intent && !batches.marks?.body.submit) batches.submit = intent;
    });
    for (const m of writes) {
      if (pendingWrites.get(m.student_id) === m) pendingWrites.delete(m.student_id);
    }
    if (submitIntent === intent) submitIntent = undefined;
    storageProblem = false;
    setState('saved_local', intent ? d.tSubLocal : d.tSaved);
  }

  function markStorageFailure() {
    storageProblem = true;
    setState('failed', d.tStorage);
    showBanner(d.tStorage, { retry: true, error: true });
  }

  function storeAndFlush(delay = 0) {
    conflict = '';
    clearTimeout(timer);
    storeChanges().then(() => {
      clearTimeout(timer);
      timer = setTimeout(flush, delay);
    }).catch(markStorageFailure);
  }

  function showCorrection(el, text, actions = {}) {
    const feedback = showFeedback(el, text, actions);
    feedback.hidden = !text;
    feedback.dataset.kind = actions.saved ? 'info' : 'error';
    el.querySelector('button[type="submit"]').disabled = !!actions.paused;
  }

  function showCorrectionBatch(b, restore) {
    const op = b.body.corrections[0];
    const el = corrections.get(op.student_id);
    if (!el) return;
    const p = b.problem;
    if (restore) el.elements.reason.value = op.reason;
    const auth = p?.code === 'unauthenticated';
    const reload = p?.code === 'mark_changed' && el.elements.from_mark.value === (op.from_mark || '');
    if (reload) el.elements.to_mark.value = '';
    showCorrection(el, auth ? d.tAuth : p?.title || (b.attempts ? d.tUncertain : d.tSaved),
      { auth, retry: auth || !p && b.attempts > 0, saved: !p && !b.attempts, paused: !p || auth || reload, reload });
  }

  function inactive(b) {
    return b.problem
      ? b.problem.code !== 'unauthenticated' || (!retry && b.problem.session === d.authSession)
      : b.attempts >= 3 && !retry;
  }

  const isPending = (m) => !m.rejected;
  const expired = (time) => Date.now() - time > TTL;
  const stale = ({ marks, batches }) => expired(batches.marks?.created_at || batches.submit?.created_at)
    || Object.values(marks).some((m) => isPending(m) && expired(Date.parse(m.marked_at)));

  function showQueue(q) {
    const { marks, batches } = q;
    for (const b of Object.values(batches).filter((b) => b.kind === 'correction')) showCorrectionBatch(b, false);
    if (!banner || storageProblem) return;
    const pending = batches.marks;
    const p = pending?.problem;
    const deliverable = Object.values(marks).filter(isPending);
    if (d.status === 'submitted') {
      let proposal = false;
      let noCorrection = false;
      for (const m of deliverable) {
        const row = rows.get(m.student_id);
        if ((row?.dataset.effectiveMark || null) === m.mark) continue;
        const label = row?.querySelector('[data-proposed-mark]');
        proposal = true;
        noCorrection ||= !corrections.has(m.student_id) || !m.mark;
        if (label) {
          label.textContent = `${d.tProposed} ${root.getAttribute('data-label-' + (m.mark || 'unmarked'))}`;
          label.hidden = false;
        }
      }
      if (proposal) return showBanner(noCorrection ? d.tNoProposals : d.tSubElsewhere, { discard: true });
    }
    if (p && p.code !== 'register_submitted') {
      const auth = p.code === 'unauthenticated';
      const incomplete = p.code === 'roster_incomplete';
      const text = auth ? d.tAuth : `${p.title || d.tFailed} ${p.missing || ''}`.trim();
      if (form) setState('failed', auth ? d.tAuth : d.tFailed);
      showBanner(text, { auth, retry: auth, reload: incomplete, discard: !auth, error: true });
    } else if (pending?.attempts) {
      if (form) setState(pending.attempts >= 3 ? 'failed' : 'saved_local', d.tUncertain);
      showBanner(d.tUncertain, { retry: true, error: true });
    } else if (stale(q)) {
      if (form) setState('failed', d.tStale);
      showBanner(d.tStale, { retry: true, discard: true });
    } else if (Object.values(marks).some((m) => m.rejected)) {
      showBanner(d.tNotRoster, { discard: true });
      if (form) setState('failed', d.tFailed);
    } else {
      showBanner(conflict || matching);
      if (!form) return;
      if (batches.submit || pending?.body.submit) setState('saved_local', d.tSubLocal);
      else if (pending || deliverable.length) setState('saved_local', d.tSaved);
      else if (receipt) setState('sent', receipt);
    }
  }

  function sealOrRead(q) {
    if (ended) return null;
    showQueue(q);
    if (!navigator.onLine || storageProblem) return null;
    const { marks, batches } = q;
    const draft = batches.marks;
    const correction = Object.values(batches).find((b) => b.kind === 'correction' && !inactive(b));
    if (correction) return correction;
    if (!retry && stale(q)) return null;
    if (draft) return inactive(draft) ? null : draft;
    if (!form) return null;
    const intent = batches.submit;
    const pending = Object.values(marks).filter(isPending);
    const ops = pending.slice(0, 200).map(({ op_id, student_id, mark, from_mark = null, marked_at }) => ({ op_id, student_id, mark, from_mark, marked_at }));
    if (!ops.length && !intent) return null;
    const submit = pending.length <= 200 && intent?.submit;
    const sealed = batch('marks', { batch_id: uuid(), base_revision: revision, ops, ...(submit && { submit }) });
    if (submit) delete batches.submit;
    batches.marks = sealed;
    return sealed;
  }

  async function settle(b, data) {
    if (data.register?.session_id !== sessionId || !data.received_at) return;
    if (b.kind === 'correction') {
      const op = b.body.corrections[0];
      const rejection = data.rejected.find((r) => r.op_id === op.op_id);
      if (rejection) return refuse(b, { ...rejection, code: rejection.reason });
      if (!data.applied.some((a) => a.op_id === op.op_id)) return;
      await queue(({ marks, batches }) => {
        if (batches[op.student_id]?.batch_id === b.batch_id) delete batches[op.student_id];
        if (marks[op.student_id]?.mark === op.to_mark) delete marks[op.student_id];
      });
      location.replace(`${d.corrUrl.replace(/\/corrections$/, '')}?corrected=${op.student_id}#${d.rowPrefix}-${op.student_id}`);
      return false;
    }
    if (typeof data.receipt_text !== 'string') return;
    const conflicts = new Map(data.conflicts.map((c) => [c.student_id, c]));
    const rejected = new Set(data.rejected.map((r) => r.op_id));
    const applied = new Set(data.applied);
    if (b.body.ops.some(o => !applied.has(o.op_id) && !rejected.has(o.op_id) && !conflicts.has(o.student_id))) return;
    const adopt = await queue((q) => {
      const { marks, batches } = q;
      if (batches.marks?.batch_id === b.batch_id) delete batches.marks;
      // Nothing becomes final before the person has seen what the school kept (FR-026).
      if (conflicts.size) delete batches.submit;
      // Kept for a page reopened offline (FR-027).
      q.confirmed ||= {};
      const resolved = [];
      for (const op of b.body.ops) {
        const held = conflicts.get(op.student_id);
        if (held || applied.has(op.op_id)) q.confirmed[op.student_id] = { mark: held ? held.server_mark ?? null : op.mark, at: data.received_at };
        const newer = pendingWrites.get(op.student_id);
        if (newer && applied.has(op.op_id)) newer.from_mark = op.mark;
        const saved = marks[op.student_id];
        if (saved?.op_id !== op.op_id) continue; // A newer tap still needs a receipt.
        if (rejected.has(op.op_id)) saved.rejected = true;
        else {
          delete marks[op.student_id];
          if (held) resolved.push(held);
        }
      }
      if (data.register.status === 'submitted') delete q.confirmed;
      return resolved;
    });
    revision = Math.max(revision, data.register.revision);
    receipt = data.receipt_text;
    for (const op of b.body.ops) if (applied.has(op.op_id)) shown.set(op.student_id, op.mark);
    for (const c of adopt) {
      if (pendingWrites.has(c.student_id)) continue;
      shown.set(c.student_id, c.server_mark ?? null);
      setMark(c.student_id, c.server_mark);
    }
    if (conflicts.size) {
      submitIntent = reviewHref = undefined;
      conflict = d.tConflictNames.replace('{names}', names([...conflicts.keys()].map((id) => ({ name: rows.get(id)?.querySelector('.att-reg-name strong')?.textContent || '' }))));
    }
    cacheStale = true;
    refresh();
    if (form && data.register.status === 'submitted') {
      setState('submitted', receipt);
      location.reload();
      return false;
    }
    return true;
  }

  async function refuse(b, p) {
    const missing = names((p.roster || []).filter((r) => p.missing?.includes(r.student_id)));
    b.problem = { code: p.code, title: p.title, missing, session: d.authSession };
    b.attempts = 0;
    await queue((q) => {
      const { batches } = q;
      const key = b.body.corrections?.[0].student_id || 'marks';
      if (batches[key]?.batch_id === b.batch_id) batches[key] = b;
      if (p.code === 'register_submitted') { delete batches.submit; delete q.confirmed; }
    });
    if (p.code === 'register_submitted' && form) {
      location.reload();
      return false;
    }
    await queue(showQueue, 'readonly');
    return false;
  }

  async function send(b) {
    const el = corrections.get(b.body.corrections?.[0].student_id);
    if (el) showCorrection(el, d.tSending, { saved: true, paused: true });
    else if (form) setState('sending', d.tSending);
    try {
      const res = await fetch(b.kind === 'marks' ? d.syncUrl : d.corrUrl, {
        method: 'POST', credentials: 'same-origin', redirect: 'error',
        headers: { 'Content-Type': 'application/json', 'X-Mb-Register-Scope': scope },
        body: JSON.stringify(b.body),
      });
      const data = await res.json();
      if (ended) return false;
      if (res.ok) {
        const settled = await settle(b, data);
        if (settled !== undefined) return settled;
      }
      if (res.status >= 400 && res.status < 500 && ![408, 429].includes(res.status) && data.code) {
        return await refuse(b, data);
      }
    } catch {}
    if (ended) return false;
    b.problem = undefined;
    b.attempts = retry ? 1 : b.attempts + 1;
    await queue(({ batches }) => {
      const key = b.body.corrections?.[0].student_id || 'marks';
      if (batches[key]?.batch_id === b.batch_id) batches[key] = b;
    });
    await queue(showQueue, 'readonly');
    if (b.attempts === 1 && 'SyncManager' in window) {
      sw?.ready.then((reg) => reg.sync.register('register-flush')).catch(() => {});
    }
    return false;
  }

  async function flush() {
    if (ended) return;
    if (sending) { again = true; return; }
    sending = true;
    try {
      await ready;
      if (retry && storageProblem) {
        await queue(restore, 'readonly');
        pendingWrites.forEach(m => setMark(m.student_id, m.mark));
        refresh();
        await storeChanges();
        storageProblem = false;
      }
      for (;;) {
        const b = await queue(sealOrRead);
        if (!b) {
          if (reviewHref) location.assign(reviewHref);
          // The kept copy of this page was made before these marks (FR-027).
          else if (cacheStale) sw?.controller?.postMessage({ type: 'cache-registers', urls: [location.origin + location.pathname] });
          cacheStale = false;
          break;
        }
        if (!await send(b)) break;
      }
    } catch {
      markStorageFailure();
    } finally {
      retry = sending = false;
      if (again) { again = false; flush(); }
    }
  }

  function restore(q) {
    if (form) {
      for (const [id, { mark, at }] of Object.entries(q.confirmed || {})) {
        if (!rows.has(id) || Date.parse(at) < Number(d.renderedAt)) continue;
        shown.set(id, mark);
        setMark(id, mark);
      }
      for (const m of Object.values(q.marks)) setMark(m.student_id, m.mark);
    }
    for (const b of Object.values(q.batches).filter((b) => b.kind === 'correction')) showCorrectionBatch(b, true);
    refresh();
  }
  // Submitted elsewhere: only the marks that differ from the school's stay here (FR-030).
  function dropEqual(q) {
    if (d.status !== 'submitted') return;
    const all = Object.values(q.marks);
    for (const m of all) if ((rows.get(m.student_id)?.dataset.effectiveMark || null) === m.mark) delete q.marks[m.student_id];
    if (!all.length || Object.keys(q.marks).length) return;
    delete q.batches.marks;
    delete q.batches.submit;
    matching = d.tMatching;
  }
  const ready = queue((q) => { dropEqual(q); restore(q); }).catch(markStorageFailure);

  if (form) {
    form.addEventListener('change', (e) => {
      if (!e.target.name?.startsWith('mark_')) return;
      localChange(e.target.name.slice(5), e.target.value);
      refresh();
      storeAndFlush(600);
    });
    form.addEventListener('submit', (e) => {
      e.preventDefault();
      if (e.submitter?.matches('[data-mark-remaining]')) {
        bulk = [];
        for (const [id, row] of rows) {
          if (row.querySelector('input:checked,[data-away]')) continue;
          setMark(id, 'present');
          localChange(id, 'present');
          bulk.push(id);
        }
        root.querySelector('[data-undo-remaining]').hidden = !bulk.length;
        refresh();
      } else if (e.submitter?.matches('[data-review]')) {
        reviewHref = e.submitter.dataset.reviewHref;
      } else {
        submitIntent = { kind: 'submit', created_at: Date.now(), submit: {
          submitted_at: new Date().toISOString(), student_ids: [...rows.keys()],
        } };
      }
      storeAndFlush();
    });
    root.querySelector('[data-undo-remaining]')?.addEventListener('click', (e) => {
      for (const id of bulk) {
        if (![...radios(id)].some((r) => r.checked && r.value === 'present')) continue;
        setMark(id, null);
        localChange(id, null);
      }
      bulk = [];
      e.currentTarget.hidden = true;
      refresh();
      storeAndFlush();
    });
  }

  function tryAgain() { retry = true; flush(); }
  root.querySelector('[data-register-retry]')?.addEventListener('click', tryAgain);
  root.querySelector('[data-register-reload]')?.addEventListener('click', () => location.reload());
  root.querySelector('[data-register-discard]')?.addEventListener('click', async () => {
    if (sending || !window.confirm(d.tDiscard)) return;
    try {
      await queue((q) => {
        q.marks = {};
        delete q.batches.marks;
        delete q.batches.submit;
      });
      location.reload();
    } catch { markStorageFailure(); }
  });

  for (const [id, el] of corrections) {
    el.querySelector('[data-register-action="retry"]').addEventListener('click', tryAgain);
    el.addEventListener('submit', async (e) => {
      e.preventDefault();
      const fd = new FormData(el);
      const from = fd.get('from_mark') || null;
      const to = fd.get('to_mark');
      if (!to || to === from) { showCorrection(el, d.tUnchanged); return; }
      const op = {
        op_id: uuid(), student_id: id, from_mark: from, to_mark: to,
        reason: String(fd.get('reason') || '').trim(), marked_at: new Date().toISOString(),
      };
      try {
        await queue(({ batches }) => {
          const old = batches[id];
          if (old && (!old.problem || old.problem.code === 'unauthenticated')) return;
          batches[id] = batch('correction', { batch_id: uuid(), corrections: [op] });
        });
        flush();
      } catch {
        showCorrection(el, d.tStorage);
      }
    });
  }

  window.addEventListener('online', flush);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) flush(); });
  sw?.addEventListener('message', ({ data }) => {
    if (data?.type === 'register-flush') flush();
    if (data?.type === 'register-context-ended') {
      ended = true;
      queue((q) => { delete q.confirmed; }).catch(() => {});
      root.remove();
      data.signedOut ? location.replace('/sign-in') : location.reload();
    }
  });
  setInterval(() => { if (navigator.onLine) flush(); }, 30_000);
  flush();
})();
