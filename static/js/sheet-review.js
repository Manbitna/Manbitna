// Lazy-loaded doubtful-first review UI, canvas crops, 3-row zoom dialog, and pile queue (feature 063).
// All copy comes from the page's [data-sr-i18n] JSON block; zero hard-coded UI strings.
(function (root) {
  'use strict';

  const ATTENDANCE_ORDER = { absent: 0, late: 1, excused: 2, present: 3 };
  let cachedLayout = null;
  let scriptPromises = Object.create(null);

  function loadScript(src) {
    if (scriptPromises[src]) return scriptPromises[src];
    scriptPromises[src] = new Promise((resolve, reject) => {
      const s = document.createElement('script');
      const nonceEl = document.querySelector('script[nonce]');
      if (nonceEl) s.setAttribute('nonce', nonceEl.nonce || nonceEl.getAttribute('nonce'));
      s.src = src;
      s.onload = () => resolve();
      s.onerror = () => { delete scriptPromises[src]; reject(new Error('load')); };
      document.head.appendChild(s);
    });
    return scriptPromises[src];
  }

  async function loadLayout() {
    if (cachedLayout) return cachedLayout;
    const res = await fetch('/data/layout_v1.json', { credentials: 'omit' });
    if (!res.ok) throw new Error('layout');
    cachedLayout = await res.json();
    return cachedLayout;
  }

  async function ensureReader() {
    const [, layout] = await Promise.all([
      window.MBSheetReader ? Promise.resolve() : loadScript('/js/sheet-reader.js'),
      loadLayout(),
    ]);
    return { reader: window.MBSheetReader, layout };
  }

  async function ensureQrDecoder() {
    if (window.MBQrDecodeWithLocation) return window.MBQrDecodeWithLocation;
    await loadScript('/js/vendor/qr-decode.js');
    if (!window.MBQrDecodeWithLocation) throw new Error('qr');
    return window.MBQrDecodeWithLocation;
  }

  async function detectQr(imageData, sourceCanvas) {
    if ('BarcodeDetector' in window) {
      try {
        const det = new BarcodeDetector({ formats: ['qr_code'] });
        const found = await det.detect(sourceCanvas || imageData);
        if (found && found.length && found[0].rawValue) {
          const pts = found[0].cornerPoints;
          if (Array.isArray(pts) && pts.length === 4) {
            return { data: found[0].rawValue, corners: pts.map((p) => ({ x: p.x, y: p.y })) };
          }
        }
      } catch (_) {}
    }
    const decode = await ensureQrDecoder();
    return decode(imageData);
  }

  function readStrings() {
    const el = document.querySelector('[data-sr-i18n]');
    if (!el) return {};
    try { return JSON.parse(el.textContent || '{}'); } catch (_) { return {}; }
  }

  function fmt(str, vars) {
    if (!str) return '';
    return String(str).replace(/\{\s*\$([a-zA-Z0-9_]+)\s*\}/g, (_, k) => (vars && vars[k] !== undefined ? String(vars[k]) : ''));
  }

  function el(tag, attrs, children) {
    const node = document.createElement(tag);
    if (attrs) {
      for (const [k, v] of Object.entries(attrs)) {
        if (v === null || v === undefined || v === false) continue;
        if (k === 'text') node.textContent = String(v);
        else if (k === 'class') node.className = v;
        else if (k.startsWith('on') && typeof v === 'function') node.addEventListener(k.slice(2), v);
        else if (v === true) node.setAttribute(k, '');
        else node.setAttribute(k, String(v));
      }
    }
    if (children) {
      for (const ch of children) {
        if (ch) node.appendChild(typeof ch === 'string' ? document.createTextNode(ch) : ch);
      }
    }
    return node;
  }

  function uuid() {
    if (window.crypto && crypto.randomUUID) return crypto.randomUUID();
    const b = crypto.getRandomValues(new Uint8Array(16));
    b[6] = (b[6] & 15) | 64;
    b[8] = (b[8] & 63) | 128;
    const h = Array.from(b, (x) => ('0' + x.toString(16)).slice(-2)).join('');
    return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
  }

  function renderCropCanvas(crop, cls) {
    const c = el('canvas', { class: `sr-crop ${cls || ''}`, 'data-sr-crop': '1', width: crop.width, height: crop.height });
    if (!crop || !crop.pixels) return c;
    const ctx = c.getContext('2d');
    const img = ctx.createImageData(crop.width, crop.height);
    const dst = img.data;
    const src = crop.pixels;
    for (let i = 0, j = 0; i < src.length; i++, j += 4) {
      const v = src[i];
      dst[j] = v; dst[j + 1] = v; dst[j + 2] = v; dst[j + 3] = 255;
    }
    ctx.putImageData(img, 0, 0);
    return c;
  }

  function clearCanvases(container) {
    if (!container) return;
    container.querySelectorAll('canvas[data-sr-crop]').forEach((c) => {
      c.width = 0;
      c.height = 0;
    });
  }

  function openZoomDialog(container, crop, t, underlineHint) {
    const prev = container.querySelector('.sr-zoom-dialog');
    if (prev) { clearCanvases(prev); prev.remove(); }
    const dlg = el('dialog', { class: 'sr-zoom-dialog' });
    const close = () => {
      clearCanvases(dlg);
      if (dlg.open) dlg.close();
      dlg.remove();
    };
    dlg.appendChild(el('div', { class: 'sr-head' }, [
      el('h3', { class: 't-heading', text: t['paper-photo-zoom-row'] }),
      el('button', { type: 'button', class: 'btn', 'data-variant': 'quiet', text: t['action-close'], onclick: close }),
    ]));
    if (crop && crop.pixels) dlg.appendChild(renderCropCanvas(crop, 'sr-zoom-canvas'));
    if (underlineHint) dlg.appendChild(el('p', { class: 'sr-note t-small', text: t['paper-photo-zoom-underline-hint'] }));
    dlg.addEventListener('cancel', (e) => { e.preventDefault(); close(); });
    container.appendChild(dlg);
    if (dlg.showModal) dlg.showModal();
    else dlg.setAttribute('open', '');
  }

  function reasonLabel(reason, t) {
    if (reason === 'multiple') return t['paper-photo-reason-double'];
    if (reason === 'multiple_underlined') return t['paper-photo-reason-double-underlined'];
    if (reason === 'faint') return t['paper-photo-reason-faint'];
    return t['paper-photo-reason-unread'];
  }

  function markLabel(val, t) {
    if (val === 'absent') return t['paper-mark-absent'];
    if (val === 'late') return t['paper-mark-late'];
    if (val === 'excused') return t['paper-mark-excused'];
    if (val === 'present') return t['paper-mark-present'];
    if (val === 'mastered' || val === 'memorized' || val === 'revision') return t[`paper-word-${val}`];
    if (['surah', 'verses', 'page', 'eighth', 'quarter', 'half', 'hizb'].includes(val)) return t[`progress-unit-choice-${val}`];
    if (val === '1') return '✓';
    if (val === '' || val === null || val === undefined) return t['paper-photo-clear-empty'];
    return String(val);
  }

  function optionsForAnswer(kind, field, t) {
    if (kind === 'attendance') {
      return [
        { value: 'absent', label: t['paper-mark-absent'], cropIdx: 0 },
        { value: 'late', label: t['paper-mark-late'], cropIdx: 1 },
        { value: 'excused', label: t['paper-mark-excused'], cropIdx: 2 },
        { value: 'present', label: t['paper-mark-present'], cropIdx: -1 },
      ];
    }
    if (field === 'owed') return [{ value: 'all', label: t['paper-col-all'], cropIdx: 0 }, { value: 'half', label: t['paper-col-half'], cropIdx: 1 }, { value: '', label: t['paper-photo-clear-empty'], cropIdx: -1 }];
    if (field === 'new_grade' || field === 'review_grade') {
      return [
        { value: 'mastered', label: t['paper-word-mastered'], cropIdx: 0 },
        { value: 'memorized', label: t['paper-word-memorized'], cropIdx: 1 },
        { value: 'revision', label: t['paper-word-revision'], cropIdx: 2 },
        { value: '', label: t['paper-photo-clear-empty'], cropIdx: -1 },
      ];
    }
    if (field === 'next_repeat') return [{ value: '5', label: '5', cropIdx: 0 }, { value: '10', label: '10', cropIdx: 1 }, { value: '20', label: '20', cropIdx: 2 }, { value: '', label: t['paper-photo-clear-empty'], cropIdx: -1 }];
    if (field === 'unit') {
      return ['surah', 'verses', 'page', 'eighth', 'quarter', 'half', 'hizb'].map((u, i) => ({
        value: u, label: t[`progress-unit-choice-${u}`], cropIdx: i,
      })).concat([{ value: '', label: t['paper-photo-clear-empty'], cropIdx: -1 }]);
    }
    return [{ value: '1', label: '✓', cropIdx: 0 }, { value: '', label: t['paper-photo-clear-empty'], cropIdx: -1 }];
  }

  function showStopCard(container, opts) {
    const t = opts.t || readStrings();
    clearCanvases(container);
    const actions = [];
    if (opts.onRetry) actions.push(el('button', { type: 'button', class: 'btn', 'data-variant': 'secondary', text: t['paper-photo-rescan'], onclick: opts.onRetry }));
    if (opts.onPickFile) actions.push(el('button', { type: 'button', class: 'btn', 'data-variant': 'secondary', text: t['paper-photo-other-pages'], onclick: opts.onPickFile }));
    if (opts.onCamera) actions.push(el('button', { type: 'button', class: 'btn', 'data-variant': 'secondary', text: t['paper-photo-try-camera'], onclick: opts.onCamera }));
    if (opts.linkHref && opts.linkLabel) actions.push(el('a', { class: 'btn', 'data-variant': 'primary', href: opts.linkHref, text: opts.linkLabel }));
    if (opts.clearBtnLabel && opts.onDrop) actions.push(el('button', { type: 'button', class: 'btn', 'data-variant': 'quiet', text: opts.clearBtnLabel, onclick: opts.onDrop }));
    if (opts.manualHref) actions.push(el('a', { class: 'btn', 'data-variant': 'quiet', href: opts.manualHref, text: t['paper-photo-manual-entry'] }));
    const panel = el('div', { class: 'sr-panel', role: 'alert', 'data-sr-stop': opts.code || 'error' }, [
      opts.title ? el('h3', { class: 't-heading', text: opts.title }) : null,
      opts.body ? el('p', { class: 'sr-note', text: opts.body }) : null,
      actions.length ? el('div', { class: 'sr-actions' }, actions) : null,
    ]);
    container.replaceChildren(panel);
  }

  function stopForError(container, code, source, opts) {
    const t = opts.t || readStrings();
    let title = '';
    let body = '';
    if (code === 'unsupported_file') body = t['paper-photo-file-unsupported'];
    else if (code === 'too_dark') body = source === 'file' ? t['paper-photo-file-too-dark'] : t['paper-photo-too-dark'];
    else if (code === 'blurry') body = source === 'file' ? t['paper-photo-file-blurry'] : t['paper-photo-blurry'];
    else if (code === 'missing_corners') body = source === 'file' ? t['paper-photo-file-missing-corners'] : t['paper-photo-move-back'];
    else if (code === 'two_sheets') body = t['paper-photo-two-sheets'];
    else if (code === 'layout_new') { title = t['paper-photo-layout-new-title']; body = t['paper-photo-layout-new-web']; }
    else if (code === 'layout_old' || code === 'unsupported_layout') body = t['paper-photo-layout-old-web'];
    else if (code === 'nocam_denied') body = t['paper-photo-nocam-web'];
    else if (code === 'nocam_none') body = t['paper-photo-nocam-none'];
    else if (code === 'conflict') body = t['paper-photo-conflict-sent'];
    else if (code === 'offline') body = t['paper-photo-network-kept'];
    else if (code === 'unknown') body = t['paper-photo-unknown-sheet'];
    else if (code === 'load_failed') body = t['paper-photo-load-failed'];
    else body = t['paper-photo-reading-error'];
    showStopCard(container, { ...opts, code, title, body, t });
  }

  function studentMap(entry) {
    const m = new Map();
    for (const s of entry.students || []) m.set(s.id, s);
    return m;
  }

  function renderAttendanceCounts(answers, t) {
    const counts = { absent: 0, late: 0, excused: 0, present: 0, confirm: 0 };
    for (const a of answers) {
      if (!a.confirmed) counts.confirm++;
      else if (counts[a.settledValue] !== undefined) counts[a.settledValue]++;
    }
    return el('div', { class: 'sr-counts' }, [
      el('span', { class: 'sr-chip', 'data-tone': 'absent', text: fmt(t['paper-photo-count-absent'], { count: counts.absent }) }),
      el('span', { class: 'sr-chip', 'data-tone': 'late', text: fmt(t['paper-photo-count-late'], { count: counts.late }) }),
      el('span', { class: 'sr-chip', 'data-tone': 'excused', text: fmt(t['paper-photo-count-excused'], { count: counts.excused }) }),
      el('span', { class: 'sr-chip', 'data-tone': 'present', text: fmt(t['paper-photo-count-present'], { count: counts.present }) }),
      el('span', { class: 'sr-chip', 'data-tone': 'warn', text: fmt(t['paper-photo-count-confirm'], { count: counts.confirm }) }),
    ]);
  }

  function fieldLabel(field, t, entry) {
    if (field === 'owed') return t['paper-col-owed'];
    if (field === 'new_grade') return t['progress-kind-new'];
    if (field === 'review_grade') return t['paper-col-review'];
    if (field === 'next_repeat') return t['paper-col-next'];
    if (field === 'unit') return t['progress-unit'];
    if (field === 'back_note') return t['paper-term-back-note'];
    if (field.startsWith('ex_') && entry && entry.exercises) {
      const idx = Number(field.slice(3));
      return entry.exercises[idx] ? entry.exercises[idx].title : field;
    }
    if (field.startsWith('ch_') && entry && entry.labels) {
      const idx = Number(field.slice(3));
      return entry.labels[idx] || field;
    }
    if (field.startsWith('h_')) return `${field.slice(2)}:00`;
    return field;
  }

  function handwritingLabel(key, t) {
    const col = key.includes(':') ? key.split(':')[1] : key;
    if (col === 'other_passage') return t['paper-photo-handwriting-other'];
    if (col === 'unit_size') return t['progress-unit-size'];
    if (col === 'start_surah') return t['progress-surah'];
    if (col === 'start_verse') return t['paper-col-verse'];
    if (col === 'new_exercises') return t['paper-exercises-new'];
    if (col === 'goal_new') return t['paper-term-goal-new'];
    if (col === 'goal_review') return t['paper-term-goal-review'];
    return col;
  }

  function renderDoubtfulRow(container, reading, answer, name, entry, t, onChange) {
    const opts = optionsForAnswer(reading.kind, answer.field, t);
    const wrap = el('div', { class: 'sr-row', 'data-state': answer.status, 'data-sr-answer': answer.id });
    const reasonBtn = el('button', {
      type: 'button', class: 'sr-reason t-small',
      'aria-label': t['paper-photo-zoom-row'],
      text: reasonLabel(answer.doubtReason, t),
      onclick: () => openZoomDialog(container, answer.rowContextCrop, t, answer.doubtReason === 'multiple_underlined'),
    });
    const heading = reading.kind === 'attendance' ? name : `${name} · ${fieldLabel(answer.field, t, entry)}`;
    wrap.appendChild(el('div', { class: 'sr-row-head' }, [
      el('bdi', { class: 't-body-strong', text: heading }),
      reasonBtn,
    ]));
    if (answer.status === 'unread') {
      wrap.appendChild(el('p', { class: 'sr-note t-small', text: t['paper-photo-fold-note'] }));
    }
    const grid = el('div', { class: 'sr-options' });
    opts.forEach((opt) => {
      const selected = answer.confirmed && answer.settledValue === opt.value;
      const suggested = !answer.confirmed && answer.proposedValue === opt.value && answer.doubtReason === 'multiple_underlined';
      const children = [];
      if (opt.cropIdx >= 0 && answer.circleCrops && answer.circleCrops[opt.cropIdx]) {
        children.push(renderCropCanvas(answer.circleCrops[opt.cropIdx], 'sr-crop-circle'));
      }
      children.push(el('span', { class: 't-small', text: opt.label }));
      grid.appendChild(el('button', {
        type: 'button', class: 'sr-option',
        'aria-pressed': selected ? 'true' : 'false',
        'data-suggested': suggested ? 'true' : null,
        onclick: () => {
          answer.settledValue = opt.value;
          answer.confirmed = true;
          onChange();
        },
      }, children));
    });
    wrap.appendChild(grid);
    if (!answer.confirmed && answer.doubtReason === 'multiple_underlined' && answer.proposedValue !== null) {
      wrap.appendChild(el('div', { class: 'sr-actions' }, [
        el('p', { class: 'sr-note t-small', text: t['paper-photo-zoom-underline-hint'] }),
        el('button', {
          type: 'button', class: 'btn', 'data-variant': 'secondary',
          text: fmt(t['paper-photo-confirm-choice'], { choice: markLabel(answer.proposedValue, t) }),
          onclick: () => {
            answer.settledValue = answer.proposedValue;
            answer.confirmed = true;
            onChange();
          },
        }),
      ]));
    }
    return wrap;
  }

  function renderClearRow(reading, answer, name, entry, t, onChange) {
    const opts = optionsForAnswer(reading.kind, answer.field, t);
    const heading = reading.kind === 'attendance' ? name : `${name} · ${fieldLabel(answer.field, t, entry)}`;
    const details = el('details', { class: 'sr-row', 'data-state': 'clear' });
    details.appendChild(el('summary', { class: 'sr-row-head' }, [
      el('bdi', { text: heading }),
      el('span', { class: 'sr-chip', 'data-tone': reading.kind === 'attendance' ? answer.settledValue : null, text: markLabel(answer.settledValue, t) }),
    ]));
    const grid = el('div', { class: 'sr-options sr-crop-inline' });
    opts.forEach((opt) => {
      const children = [];
      if (opt.cropIdx >= 0 && answer.circleCrops && answer.circleCrops[opt.cropIdx]) {
        children.push(renderCropCanvas(answer.circleCrops[opt.cropIdx], 'sr-crop-circle'));
      }
      children.push(el('span', { class: 't-small', text: opt.label }));
      grid.appendChild(el('button', {
        type: 'button', class: 'sr-option',
        'aria-pressed': answer.settledValue === opt.value ? 'true' : 'false',
        onclick: () => {
          answer.settledValue = opt.value;
          answer.confirmed = true;
          onChange();
        },
      }, children));
    });
    details.appendChild(grid);
    return details;
  }

  function pageStatusBar(reading, t, onAddPage, manualBase) {
    const donePages = Object.keys(reading.pages).map(Number).sort((a, b) => a - b);
    const missing = [];
    for (let p = 1; p <= reading.totalPages; p++) {
      if (!reading.pages[p]) missing.push(p);
    }
    const items = [
      el('p', { class: 'sr-note t-small', text: fmt(t['paper-photo-pages-progress'], { done: donePages.length, total: reading.totalPages }) }),
    ];
    if (missing.length) {
      items.push(el('p', { class: 'sr-note t-small', text: fmt(t['paper-photo-missing-pages'], { pages: missing.join(', ') }) }));
      const actions = [];
      if (onAddPage) actions.push(el('button', { type: 'button', class: 'btn', 'data-variant': 'secondary', text: fmt(t['paper-photo-next-missing-page'], { page: missing[0] }), onclick: onAddPage }));
      if (manualBase) actions.push(el('a', { class: 'btn', 'data-variant': 'quiet', href: manualBase, text: fmt(t['paper-photo-page-manual'], { page: missing[0] }) }));
      if (actions.length) items.push(el('div', { class: 'sr-actions' }, actions));
    }
    return el('div', { class: 'stack' }, items);
  }

  function buildAttendanceSubmission(reading, entry, sessionIdx, sessionId, joinedMarks) {
    const session = (entry.sessions || []).find((s) => s.id === sessionId);
    const roster = new Set((session && session.students) || []);
    const exceptions = [];
    for (const p of Object.values(reading.pages)) {
      for (const a of p.answers) {
        if (a.day !== sessionIdx || !a.studentId || !roster.has(a.studentId)) continue;
        if (a.settledValue && a.settledValue !== 'present') {
          exceptions.push({ student_id: a.studentId, mark: a.settledValue });
        }
      }
    }
    for (const [studentId, mark] of Object.entries(joinedMarks || {})) {
      if (roster.has(studentId) && mark && mark !== 'present') {
        exceptions.push({ student_id: studentId, mark });
      }
    }
    return exceptions;
  }

  function buildNonAttendancePayload(reading, entry, hwValues, batchId, keepOpen) {
    const kind = reading.kind;
    const byStudent = new Map();
    const rowByIdx = new Map();
    for (const p of Object.values(reading.pages)) {
      for (const a of p.answers) {
        if (kind === 'availability') {
          if (!rowByIdx.has(a.row)) rowByIdx.set(a.row, {});
          rowByIdx.get(a.row)[a.field] = a.settledValue;
          continue;
        }
        if (!a.studentId) continue;
        if (!byStudent.has(a.studentId)) byStudent.set(a.studentId, { row: a.row, fields: {} });
        byStudent.get(a.studentId).fields[a.field] = a.settledValue;
      }
    }
    if (kind === 'availability') {
      const days = entry.days || [];
      const windows = [];
      for (const [rowIdx, fields] of rowByIdx.entries()) {
        const day = days[rowIdx];
        if (!day) continue;
        for (const [f, v] of Object.entries(fields)) {
          if (v === '1' && f.startsWith('h_')) {
            const hh = Number(f.slice(2));
            const start = `${String(hh).padStart(2, '0')}:00`;
            const end = `${String(hh + 1).padStart(2, '0')}:00`;
            windows.push({ weekday: day.weekday, start, end });
          }
        }
      }
      return { batch_id: batchId, keep_open: !!keepOpen, from_photo: true, windows };
    }
    const rows = [];
    for (const [studentId, info] of byStudent.entries()) {
      const f = info.fields;
      const r = info.row;
      if (kind === 'recitation') {
        const stInfo = (entry.students || []).find((s) => s.id === studentId);
        const owedAsked = stInfo && stInfo.suggested ? Number(stInfo.suggested.owed) : 0;
        const item = { student_id: studentId };
        if (owedAsked > 0 && f.owed === 'all') item.done = owedAsked;
        else if (owedAsked > 0 && f.owed === 'half') item.done = Math.round(owedAsked / 2);
        if (f.new_grade) item.new = { word: f.new_grade };
        if (f.review_grade) item.review = { word: f.review_grade };
        if (f.next_repeat) item.repeat = Number(f.next_repeat);
        rows.push(item);
      } else if (kind === 'start') {
        const item = { student_id: studentId };
        const sz = Number((hwValues[`${r}:unit_size`] || '').trim());
        if (f.unit) item.unit = { unit: f.unit, size: Number.isFinite(sz) && sz > 0 ? sz : 1 };
        const su = Number((hwValues[`${r}:start_surah`] || '').trim());
        const vs = Number((hwValues[`${r}:start_verse`] || '').trim());
        if (Number.isFinite(su) && su > 0) item.start = { surah: su, verse: Number.isFinite(vs) && vs > 0 ? vs : 1 };
        rows.push(item);
      } else if (kind === 'exercises') {
        const handed = [];
        (entry.exercises || []).forEach((ex, i) => { if (f[`ex_${i}`] === '1') handed.push(ex.id); });
        rows.push({ student_id: studentId, handed_in: handed });
      } else if (kind === 'term') {
        const choices = [];
        for (let i = 0; i < 9; i++) if (f[`ch_${i}`] === '1') choices.push(i);
        const gn = Number((hwValues[`${r}:goal_new`] || '').trim());
        const gr = Number((hwValues[`${r}:goal_review`] || '').trim());
        rows.push({
          student_id: studentId,
          choices,
          feedback: '',
          home_activity: '',
          goal_new: Number.isFinite(gn) && gn > 0 ? gn : null,
          goal_review: Number.isFinite(gr) && gr > 0 ? gr : null,
        });
      }
    }
    return { batch_id: batchId, keep_open: !!keepOpen, from_photo: true, rows };
  }

  function mountReview(container, opts) {
    const t = opts.t || readStrings();
    const { reading, entry, sheetsBase, onRescan, onDrop, onSaved, onFailed, onNext, duplicatePage } = opts;
    const mode = opts.mode || 'summary'; // 'summary' | 'review' | 'preview'
    const state = {
      stage: mode,
      sessionIdx: 0,
      takenConfirmed: {},
      joinedMarks: {},
      hwValues: {},
      error: '',
      busy: false,
      batchId: uuid(),
    };
    const sessions = (entry && entry.sessions) || [];
    const activeSessionIdx = sessions.findIndex((s) => s.state === 'open');
    if (activeSessionIdx >= 0) state.sessionIdx = activeSessionIdx;
    for (const p of Object.values(reading.pages)) {
      for (const [d, v] of Object.entries(p.takenProposed || {})) {
        if (v) state.takenConfirmed[Number(d)] = true;
      }
    }
    const pupils = studentMap(entry || {});
    const manualHref = opts.manualHref || `${sheetsBase}/${reading.sheetId}`;

    function activeAnswers() {
      const all = [];
      for (const p of Object.values(reading.pages)) {
        for (const a of p.answers) {
          if (reading.kind === 'attendance') {
            const s = sessions[a.day];
            if (!s || s.state !== 'open') continue;
            if (a.day !== state.sessionIdx) continue;
            if (a.studentId && s.students && !s.students.includes(a.studentId)) continue;
          }
          all.push(a);
        }
      }
      return all;
    }

    function allHwEntries() {
      const out = [];
      for (const p of Object.values(reading.pages)) {
        for (const [k, crop] of Object.entries(p.handwritingCrops || {})) {
          out.push({ key: k, crop, page: p.pageNumber });
        }
      }
      return out;
    }

    function render() {
      clearCanvases(container);
      const panel = el('section', { class: 'sr-panel', 'data-sr-review': reading.kind });
      const sheetInfo = entry && entry.sheet ? entry.sheet : { number: reading.number, title: reading.kind, teacher: '' };
      panel.appendChild(el('div', { class: 'sr-head' }, [
        el('div', {}, [
          el('h2', { class: 't-heading', text: fmt(t['paper-photo-sheet-named'], { number: sheetInfo.number, title: sheetInfo.title, teacher: sheetInfo.teacher }) }),
          el('p', { class: 'sr-note t-small', text: t['paper-photo-private-note-web'] }),
        ]),
        el('div', { class: 'sr-actions' }, [
          onRescan ? el('button', { type: 'button', class: 'btn', 'data-variant': 'secondary', text: t['paper-photo-rescan'], onclick: onRescan }) : null,
          el('button', { type: 'button', class: 'btn', 'data-variant': 'quiet', text: t['paper-photo-drop-reading'], onclick: () => { window.MBSheetReader.disposeReading(reading); clearCanvases(container); if (onDrop) onDrop(); } }),
        ]),
      ]));

      if (duplicatePage) {
        const nextMissing = Array.from({ length: reading.totalPages }, (_, i) => i + 1).find((p) => !reading.pages[p]) || reading.totalPages;
        panel.appendChild(el('div', { class: 'banner', 'data-kind': 'warning', role: 'status', text: fmt(t['paper-photo-page-duplicate'], { shown: duplicatePage, next: nextMissing }) }));
      }
      if (reading.totalPages > 1) {
        panel.appendChild(pageStatusBar(reading, t, onRescan, manualHref));
      }
      if (state.error) {
        panel.appendChild(el('p', { class: 'banner', 'data-kind': 'error', role: 'alert', text: state.error }));
      }

      const anyCutoff = Object.values(reading.pages).some((p) => p.exceedsDoubtCutoff);
      if (anyCutoff) {
        const all = activeAnswers();
        const clearCount = all.filter((a) => a.status === 'clear').length;
        panel.appendChild(el('div', { class: 'stack' }, [
          el('h3', { class: 't-heading', text: t['paper-photo-mostly-doubtful-title'] }),
          el('p', { class: 'sr-note', text: t['paper-photo-mostly-doubtful-body'] }),
          el('p', { class: 't-small', text: fmt(t['paper-photo-clear-of-total'], { clear: clearCount, total: all.length }) }),
          el('div', { class: 'sr-actions' }, [
            onRescan ? el('button', { type: 'button', class: 'btn', 'data-variant': 'primary', text: t['paper-photo-rescan'], onclick: onRescan }) : null,
            el('a', { class: 'btn', 'data-variant': 'secondary', href: manualHref, text: t['paper-photo-manual-entry'] }),
          ]),
        ]));
        container.replaceChildren(panel);
        return;
      }

      if (reading.kind === 'attendance' && sessions.length > 0) {
        const picker = el('div', { class: 'sr-actions' });
        sessions.forEach((s, idx) => {
          if (s.state === 'sent') {
            picker.appendChild(el('span', { class: 'sr-chip', text: `${s.day || s.label}: ${t['paper-photo-day-sent-locked']}` }));
            return;
          }
          if (s.state !== 'open') return;
          picker.appendChild(el('button', {
            type: 'button', class: 'btn',
            'data-variant': idx === state.sessionIdx ? 'primary' : 'secondary',
            text: s.day || s.label,
            onclick: () => { state.sessionIdx = idx; render(); },
          }));
        });
        panel.appendChild(picker);
      }

      const answers = activeAnswers();
      const hwItems = allHwEntries();
      const doubtful = answers.filter((a) => !a.confirmed);
      const clear = answers.filter((a) => a.confirmed);

      if (state.stage === 'summary') {
        if (reading.kind === 'attendance') {
          panel.appendChild(renderAttendanceCounts(answers, t));
        } else {
          panel.appendChild(el('div', { class: 'sr-counts' }, [
            el('span', { class: 'sr-chip', 'data-tone': 'warn', text: fmt(t['paper-photo-to-confirm-count'], { count: doubtful.length }) }),
            el('span', { class: 'sr-chip', 'data-tone': 'present', text: fmt(t['paper-photo-clear-count'], { count: clear.length }) }),
            hwItems.length ? el('span', { class: 'sr-chip', text: fmt(t['paper-photo-handwriting-count'], { count: hwItems.length }) }) : null,
          ]));
        }
        panel.appendChild(el('div', { class: 'sr-actions' }, [
          el('button', { type: 'button', class: 'btn', 'data-variant': 'primary', text: t['paper-photo-review'], onclick: () => { state.stage = 'review'; render(); } }),
          onRescan ? el('button', { type: 'button', class: 'btn', 'data-variant': 'secondary', text: t['paper-photo-another-sheet'], onclick: onRescan }) : null,
          el('a', { class: 'btn', 'data-variant': 'quiet', href: manualHref, text: t['paper-photo-manual-entry'] }),
        ]));
        container.replaceChildren(panel);
        return;
      }

      if (state.stage === 'preview' && reading.kind === 'attendance') {
        const s = sessions[state.sessionIdx];
        panel.appendChild(el('h3', { class: 't-heading', text: t['paper-photo-review-day'] }));
        panel.appendChild(renderAttendanceCounts(answers, t));
        panel.appendChild(el('p', { class: 'sr-note', text: s && s.alerts ? t['paper-review-alerts'] : t['paper-review-quiet'] }));
        panel.appendChild(el('div', { class: 'sr-actions' }, [
          el('button', {
            type: 'button', class: 'btn', 'data-variant': 'primary', disabled: state.busy,
            text: t['paper-photo-send-day'],
            onclick: async () => {
              state.busy = true; state.error = ''; render();
              try {
                const res = await fetch(`${sheetsBase}/${reading.sheetId}/attendance`, {
                  method: 'POST', credentials: 'same-origin',
                  headers: { 'Content-Type': 'application/json' },
                  body: JSON.stringify({
                    batch_id: state.batchId,
                    session_id: s.id,
                    taken: true,
                    preview: false,
                    from_photo: true,
                    exceptions: buildAttendanceSubmission(reading, entry, state.sessionIdx, s.id, state.joinedMarks),
                  }),
                });
                if (res.status === 409) {
                  state.error = t['paper-photo-conflict-sent']; state.busy = false;
                  if (onFailed) onFailed(reading.sheetId);
                  render();
                  return;
                }
                if (!res.ok) throw new Error('send');
                window.MBSheetReader.disposeReading(reading);
                clearCanvases(container);
                const done = el('div', { class: 'sr-panel' }, [
                  el('p', { class: 't-body-strong', text: t['paper-notice-sent'] }),
                  el('div', { class: 'sr-actions' }, [
                    onNext ? el('button', { type: 'button', class: 'btn', 'data-variant': 'primary', text: t['paper-photo-next-sheet'], onclick: onNext }) : null,
                    el('a', { class: 'btn', 'data-variant': 'secondary', href: manualHref, text: t['paper-photo-open-register'] }),
                  ]),
                ]);
                container.replaceChildren(done);
                if (onSaved) onSaved(reading.sheetId);
              } catch (_) {
                state.busy = false;
                state.error = navigator.onLine ? t['paper-photo-reading-error'] : t['paper-photo-network-kept'];
                if (onFailed) onFailed(reading.sheetId);
                render();
              }
            },
          }),
          el('button', { type: 'button', class: 'btn', 'data-variant': 'secondary', text: t['paper-photo-back-to-form'], onclick: () => { state.stage = 'review'; render(); } }),
        ]));
        container.replaceChildren(panel);
        return;
      }

      // Doubtful / unread rows first (open).
      const unreadCount = answers.filter((a) => a.status === 'unread').length;
      if (unreadCount > 0) {
        panel.appendChild(el('div', { class: 'sr-actions' }, [
          el('p', { class: 'sr-note t-small', text: fmt(t['paper-photo-unread-count'], { count: unreadCount }) }),
          onRescan ? el('button', { type: 'button', class: 'btn', 'data-variant': 'secondary', text: t['paper-photo-rescan-missing'], onclick: onRescan }) : null,
        ]));
      }
      for (const a of doubtful) {
        const who = a.studentId ? (pupils.get(a.studentId)?.name || '') : (entry.days && entry.days[a.row]?.label) || String(a.row + 1);
        panel.appendChild(renderDoubtfulRow(container, reading, a, who, entry, t, render));
      }

      // Handwriting crops beside empty inputs (never guessed, FR-009).
      for (const hw of hwItems) {
        const rowNum = Number(hw.key.split(':')[0]);
        const who = hw.key.startsWith('sheet:') ? '' : (entry.students && entry.students[rowNum]?.name) || '';
        const input = el('input', {
          type: 'text', class: 'field',
          placeholder: t['paper-photo-handwriting-empty'],
          value: state.hwValues[hw.key] || '',
          oninput: (e) => { state.hwValues[hw.key] = e.target.value; },
        });
        panel.appendChild(el('div', { class: 'sr-row' }, [
          el('div', { class: 'sr-row-head' }, [
            el('span', { class: 't-body-strong', text: who ? `${who} · ${handwritingLabel(hw.key, t)}` : handwritingLabel(hw.key, t) }),
          ]),
          el('div', { class: 'sr-hw-row' }, [renderCropCanvas(hw.crop, 'sr-hw-crop'), input]),
        ]));
      }

      // Joined pupils added after printing (attendance).
      if (reading.kind === 'attendance' && sessions[state.sessionIdx]) {
        const s = sessions[state.sessionIdx];
        const printedSet = new Set(entry.printed_students || []);
        const joined = (s.students || []).filter((id) => !printedSet.has(id));
        if (joined.length) {
          const box = el('div', { class: 'sr-row' }, [el('strong', { text: t['paper-photo-joined-pupils'] })]);
          for (const id of joined) {
            const pName = pupils.get(id)?.name || id;
            const sel = el('select', { 'aria-label': pName, onchange: (e) => { state.joinedMarks[id] = e.target.value; } }, [
              ['present', 'absent', 'late', 'excused'].map((m) => el('option', { value: m, text: t[`paper-mark-${m}`], selected: (state.joinedMarks[id] || 'present') === m })),
            ].flat());
            box.appendChild(el('div', { class: 'sr-row-head' }, [el('bdi', { text: pName }), sel]));
          }
          panel.appendChild(box);
        }
      }

      // Clear rows collapsed below, ordered absent/late/excused/present for attendance.
      if (clear.length) {
        const orderedClear = reading.kind === 'attendance'
          ? clear.slice().sort((a, b) => (ATTENDANCE_ORDER[a.settledValue] ?? 9) - (ATTENDANCE_ORDER[b.settledValue] ?? 9))
          : clear;
        const details = el('details', { class: 'sr-clear' }, [
          el('summary', {}, [el('span', { text: fmt(t['paper-photo-clear-rows'], { count: orderedClear.length }) })]),
        ]);
        const list = el('div', { class: 'sr-clear-list' });
        for (const a of orderedClear) {
          const who = a.studentId ? (pupils.get(a.studentId)?.name || '') : (entry.days && entry.days[a.row]?.label) || String(a.row + 1);
          list.appendChild(renderClearRow(reading, a, who, entry, t, render));
        }
        details.appendChild(list);
        panel.appendChild(details);
      }

      // Taken checkbox gate (061 FR-019, 063 FR-016).
      let takenReady = true;
      if (reading.kind === 'attendance' && sessions[state.sessionIdx]) {
        takenReady = !!state.takenConfirmed[state.sessionIdx];
        const cb = el('input', {
          type: 'checkbox', checked: takenReady,
          onchange: (e) => { state.takenConfirmed[state.sessionIdx] = e.target.checked; render(); },
        });
        panel.appendChild(el('label', { class: 'sr-taken', 'data-unconfirmed': takenReady ? null : 'true' }, [
          cb, el('span', { text: takenReady ? t['paper-taken'] : t['paper-photo-taken-unconfirmed'] }),
        ]));
      }

      const ready = doubtful.length === 0 && takenReady;
      const submitBtn = el('button', {
        type: 'button', class: 'btn', 'data-variant': 'primary',
        disabled: !ready || state.busy,
        text: opts.onApplyToForm ? t['paper-photo-apply-to-form'] : (reading.kind === 'attendance' ? t['paper-photo-review-day'] : t['paper-photo-save-confirm']),
        onclick: async () => {
          if (opts.onApplyToForm) {
            opts.onApplyToForm({ reading, entry, sessionIdx: state.sessionIdx, taken: takenReady, joinedMarks: state.joinedMarks, hwValues: state.hwValues });
            return;
          }
          if (reading.kind === 'attendance') {
            const s = sessions[state.sessionIdx];
            state.busy = true; state.error = ''; render();
            try {
              const res = await fetch(`${sheetsBase}/${reading.sheetId}/attendance`, {
                method: 'POST', credentials: 'same-origin',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({
                  batch_id: state.batchId,
                  session_id: s.id,
                  taken: true,
                  preview: true,
                  from_photo: true,
                  exceptions: buildAttendanceSubmission(reading, entry, state.sessionIdx, s.id, state.joinedMarks),
                }),
              });
              if (res.status === 409) { state.error = t['paper-photo-conflict-sent']; state.busy = false; render(); return; }
              if (!res.ok) throw new Error('preview');
              state.busy = false; state.stage = 'preview'; render();
            } catch (_) {
              state.busy = false;
              state.error = navigator.onLine ? t['paper-photo-reading-error'] : t['paper-photo-network-kept'];
              render();
            }
          } else {
            state.busy = true; state.error = ''; render();
            try {
              const payload = buildNonAttendancePayload(reading, entry, state.hwValues, state.batchId, false);
              const res = await fetch(`${sheetsBase}/${reading.sheetId}/save`, {
                method: 'PUT', credentials: 'same-origin',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(payload),
              });
              if (!res.ok) {
                const err = await res.json().catch(() => null);
                state.error = (err && err.title) || t['paper-photo-reading-error'];
                state.busy = false;
                if (onFailed) onFailed(reading.sheetId);
                render();
                return;
              }
              window.MBSheetReader.disposeReading(reading);
              clearCanvases(container);
              container.replaceChildren(el('div', { class: 'sr-panel' }, [
                el('p', { class: 't-body-strong', text: t['paper-notice-saved'] }),
                el('div', { class: 'sr-actions' }, [
                  onNext ? el('button', { type: 'button', class: 'btn', 'data-variant': 'primary', text: t['paper-photo-next-sheet'], onclick: onNext }) : null,
                  el('a', { class: 'btn', 'data-variant': 'secondary', href: manualHref, text: t['paper-photo-open-sheet'] }),
                ]),
              ]));
              if (onSaved) onSaved(reading.sheetId);
            } catch (_) {
              state.busy = false;
              state.error = navigator.onLine ? t['paper-photo-reading-error'] : t['paper-photo-network-kept'];
              if (onFailed) onFailed(reading.sheetId);
              render();
            }
          }
        },
      });
      panel.appendChild(el('div', { class: 'sr-actions' }, [
        submitBtn,
        el('a', { class: 'btn', 'data-variant': 'quiet', href: manualHref, text: t['paper-photo-manual-entry'] }),
      ]));
      container.replaceChildren(panel);
    }

    render();
  }

  function renderPileQueue(container, queue, opts) {
    const t = opts.t || readStrings();
    const items = queue.queueDisplayItems();
    if (!items.length) { container.replaceChildren(); return; }
    const panel = el('section', { class: 'sr-panel' });
    panel.appendChild(el('div', { class: 'sr-head' }, [
      el('h2', { class: 't-heading', text: t['paper-photo-queue-title'] }),
      el('p', { class: 'sr-note t-small', text: t['paper-photo-queue-private-web'] }),
    ]));
    const list = el('ul', { class: 'sr-queue' });
    for (const item of items) {
      const info = [];
      if (item.state === 'saved') info.push(t['paper-notice-saved']);
      else if (item.state === 'failed') info.push(t['paper-photo-reading-error']);
      else {
        if (item.pendingCount > 0) info.push(fmt(t['paper-photo-to-confirm-count'], { count: item.pendingCount }));
        if (item.handwritingCount > 0) info.push(fmt(t['paper-photo-handwriting-count'], { count: item.handwritingCount }));
        if (!info.length) info.push(t['paper-photo-queue-ready']);
      }
      const actions = [];
      if (item.reading && item.state !== 'saved') {
        actions.push(el('button', { type: 'button', class: 'btn', 'data-variant': 'primary', text: t['paper-photo-review'], onclick: () => opts.onOpen(item.sheet.id) }));
        actions.push(el('button', { type: 'button', class: 'btn', 'data-variant': 'quiet', text: t['paper-photo-skip-sheet'], onclick: () => opts.onRemove(item.sheet.id) }));
      }
      list.appendChild(el('li', { class: 'sr-queue-item' }, [
        el('div', {}, [
          el('strong', { text: fmt(t['paper-photo-sheet-named'], { number: item.sheet.number, title: item.sheet.title, teacher: item.sheet.teacher }) }),
          el('p', { class: 'sr-note t-small', text: info.join(' · ') }),
        ]),
        el('div', { class: 'sr-actions' }, actions),
      ]));
    }
    panel.appendChild(list);
    container.replaceChildren(panel);
  }

  function applyReadingToForm(form, payload, t) {
    const { reading, entry, sessionIdx, taken, joinedMarks, hwValues } = payload;
    let fp = form.querySelector('input[name="from_photo"]');
    if (!fp) {
      fp = el('input', { type: 'hidden', name: 'from_photo', value: '1' });
      form.appendChild(fp);
    }
    fp.value = '1';

    form.querySelectorAll('[data-sr-inline-crop]').forEach((n) => { clearCanvases(n); n.remove(); });
    const attachCrop = (input, crop, label) => {
      if (!input || !crop || !crop.pixels) return;
      const box = el('div', { class: 'sr-hw-row sr-crop-inline', 'data-sr-inline-crop': '1' }, [
        renderCropCanvas(crop, 'sr-hw-crop'),
        label ? el('span', { class: 'sr-note t-small', text: label }) : null,
      ]);
      input.insertAdjacentElement('afterend', box);
    };

    if (reading.kind === 'attendance') {
      const s = (entry.sessions || [])[sessionIdx];
      if (!s) return;
      const tk = form.querySelector(`input[name="taken_${s.id}"]`);
      if (tk) tk.checked = !!taken;
      for (const p of Object.values(reading.pages)) {
        for (const a of p.answers) {
          if (a.day !== sessionIdx || !a.studentId) continue;
          const sel = form.querySelector(`select[name="mark_${s.id}_${a.studentId}"]`);
          if (sel) sel.value = a.settledValue === 'present' ? '' : (a.settledValue || '');
        }
      }
      for (const [sid, mark] of Object.entries(joinedMarks || {})) {
        const sel = form.querySelector(`select[name="mark_${s.id}_${sid}"]`);
        if (sel) sel.value = mark === 'present' ? '' : mark;
      }
      return;
    }

    for (const p of Object.values(reading.pages)) {
      for (const a of p.answers) {
        if (reading.kind === 'availability') {
          const day = (entry.days || [])[a.row];
          if (!day || !a.field.startsWith('h_')) continue;
          const hh = Number(a.field.slice(2));
          const cb = form.querySelector(`input[name="slot"][value="${day.weekday}:${hh}"]`);
          if (cb) cb.checked = a.settledValue === '1';
          continue;
        }
        if (!a.studentId) continue;
        if (reading.kind === 'recitation') {
          if (a.field === 'owed') {
            const stInfo = (entry.students || []).find((s) => s.id === a.studentId);
            const owedAsked = stInfo && stInfo.suggested ? Number(stInfo.suggested.owed) : 0;
            const doneEl = form.querySelector(`[name="done_${a.studentId}"]`);
            if (doneEl && owedAsked > 0 && (a.settledValue === 'all' || a.settledValue === 'half')) {
              doneEl.value = String(a.settledValue === 'all' ? owedAsked : Math.round(owedAsked / 2));
            }
          }
          if (a.field === 'new_grade') { const el_ = form.querySelector(`[name="new_${a.studentId}"]`); if (el_) el_.value = a.settledValue || ''; }
          if (a.field === 'review_grade') { const el_ = form.querySelector(`[name="rev_${a.studentId}"]`); if (el_) el_.value = a.settledValue || ''; }
          if (a.field === 'next_repeat') { const el_ = form.querySelector(`[name="repeat_${a.studentId}"]`); if (el_) el_.value = a.settledValue || ''; }
        } else if (reading.kind === 'start' && a.field === 'unit') {
          const unitNum = { surah: '1', verses: '2', page: '3', eighth: '4', quarter: '5', half: '6', hizb: '7' }[a.settledValue] || '';
          const el_ = form.querySelector(`[name="unit_${a.studentId}"]`);
          if (el_) el_.value = unitNum;
        } else if (reading.kind === 'exercises' && a.field.startsWith('ex_')) {
          const ex = (entry.exercises || [])[Number(a.field.slice(3))];
          if (ex) {
            const cb = form.querySelector(`input[name="ex_${a.studentId}"][value="${ex.id}"]:not(:disabled)`);
            if (cb) cb.checked = a.settledValue === '1';
          }
        } else if (reading.kind === 'term' && a.field.startsWith('ch_')) {
          const idx = Number(a.field.slice(3));
          const cb = form.querySelector(`input[name="ch_${a.studentId}"][value="${idx}"]`);
          if (cb) { cb.checked = a.settledValue === '1'; cb.dispatchEvent(new Event('change', { bubbles: true })); }
        }
      }
      for (const [k, crop] of Object.entries(p.handwritingCrops || {})) {
        if (k === 'sheet:new_exercises') {
          attachCrop(form.querySelector('input[name="nt_0"]'), crop, t['paper-photo-handwriting-empty']);
          continue;
        }
        const [rStr, col] = k.split(':');
        const st = (entry.students || [])[Number(rStr)];
        if (!st) continue;
        const map = {
          other_passage: `osurah_${st.id}`,
          unit_size: `size_${st.id}`,
          start_surah: `surah_${st.id}`,
          start_verse: `verse_${st.id}`,
          goal_new: `gn_${st.id}`,
          goal_review: `gr_${st.id}`,
        };
        const field = map[col];
        if (!field) continue;
        const target = form.querySelector(`[name="${field}"]`);
        if (target) {
          const det = target.closest('details');
          if (det) det.open = true;
          if (hwValues[k]) target.value = hwValues[k];
          attachCrop(target, crop, t['paper-photo-handwriting-empty']);
        }
      }
    }
  }

  function captureStreamFrame(video, reader) {
    const w = video.videoWidth;
    const h = video.videoHeight;
    if (!w || !h) return null;
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    const ctx = c.getContext('2d', { willReadFrequently: true });
    ctx.drawImage(video, 0, 0, w, h);
    const img = ctx.getImageData(0, 0, w, h);
    c.width = 0;
    c.height = 0;
    return { imageData: img, frame: { width: w, height: h, y: reader.rgbaToLuma(img.data, w, h) } };
  }

  function initEntry(entryRoot, initial) {
    if (!entryRoot || entryRoot._mbSheetInit) return;
    entryRoot._mbSheetInit = true;
    const sheetId = entryRoot.dataset.sheetId;
    const sheetsBase = entryRoot.dataset.sheetsBase;
    const fileIn = entryRoot.querySelector('[data-se-file]');
    const camBtn = entryRoot.querySelector('[data-se-camera]');
    const stopBtn = entryRoot.querySelector('[data-se-stop]');
    const video = entryRoot.querySelector('[data-se-video]');
    const mount = entryRoot.querySelector('[data-sr-mount]');
    const form = document.querySelector('form[action$="/enter"]') || document.querySelector('main form[method="post"]');
    let stream = null;
    let timer = 0;
    let reading = null;
    let cachedEntry = null;

    function clearEntry() {
      if (timer) { clearTimeout(timer); timer = 0; }
      if (stream) { stream.getTracks().forEach((tr) => tr.stop()); stream = null; }
      if (video) { video.srcObject = null; video.hidden = true; }
      if (stopBtn) stopBtn.hidden = true;
    }
    function dispose() {
      clearEntry();
      if (reading && window.MBSheetReader) window.MBSheetReader.disposeReading(reading);
      reading = null;
      if (mount) { clearCanvases(mount); mount.replaceChildren(); }
      if (form) clearCanvases(form);
    }
    function fetchEntry() {
      if (cachedEntry) return Promise.resolve(cachedEntry);
      return fetch(`${sheetsBase}/${sheetId}/entry`, { credentials: 'same-origin' })
        .then((r) => { if (!r.ok) throw new Error('entry'); return r.json(); })
        .then((d) => { cachedEntry = d; return d; });
    }
    function runRead(ctx, qrData, frame, qrCorners, source) {
      return Promise.all([
        fetchEntry(),
        fetch(`${sheetsBase}/resolve`, {
          method: 'POST',
          credentials: 'same-origin',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ code: qrData }),
        }).then((r) => (r.ok ? r.json() : {})).catch(() => ({})),
      ]).then((pair) => {
        const entry = pair[0];
        const resolved = pair[1];
        const sheet = entry.sheet;
        const rd = ctx.reader;
        const tr = readStrings();
        if (resolved.sheet && resolved.sheet.id !== sheet.id) { stopForError(mount, 'unknown', source, { t: tr }); return false; }
        if (sheet.layout > rd.SUPPORTED_MAX_LAYOUT) { stopForError(mount, 'layout_new', source, { t: tr }); return false; }
        const dayCount = sheet.kind === 'attendance' ? (entry.sessions || []).length : 1;
        const printed = entry.printed_students || [];
        const pageSize = entry.page_size || printed.length || 20;
        const pageNum = resolved.page || 1;
        const pupilCount = sheet.kind === 'availability' ? 7 : Math.min(pageSize, Math.max(0, printed.length - (pageNum - 1) * pageSize));
        const out = rd.readSheet(sheet.kind, frame, qrCorners || [], ctx.layout, {
          dayCount,
          pupilCount,
          pageNumber: pageNum,
          printedStudents: printed,
          sessionIds: (entry.sessions || []).map((s) => s.id),
          extractCrops: true,
        });
        if (!out.ok) {
          stopForError(mount, out.error, source, { t: tr, onPickFile: fileIn ? () => fileIn.click() : null });
          return false;
        }
        clearEntry();
        let duplicate = null;
        if (reading && reading.sheetId === sheet.id) {
          if (reading.pages[pageNum] && !reading.pages[pageNum].answers.some((a) => a.status === 'unread')) duplicate = pageNum;
          rd.rescanMerge(reading, out.page);
        } else {
          reading = { sheetId: sheet.id, number: sheet.number, kind: sheet.kind, layout: sheet.layout, totalPages: sheet.pages || 1, pages: {}, createdAtMs: Date.now() };
          reading.pages[pageNum] = out.page;
        }
        mountReview(mount, {
          reading,
          entry,
          sheetsBase,
          duplicatePage: duplicate,
          mode: 'review',
          t: tr,
          onRescan: fileIn ? () => fileIn.click() : null,
          onDrop: dispose,
          onApplyToForm(payload) {
            if (form) applyReadingToForm(form, payload, tr);
            rd.disposeReading(reading);
            reading = null;
            clearCanvases(mount);
            mount.replaceChildren();
            if (form) form.scrollIntoView({ behavior: 'smooth', block: 'start' });
          },
        });
        return true;
      });
    }
    function readFile(f) {
      if (!f) return;
      ensureReader().then((ctx) => ctx.reader.decodeImageFile(f).then((dec) => {
        if (!dec.ok) { stopForError(mount, dec.error, 'file', { onPickFile: fileIn ? () => fileIn.click() : null }); return; }
        return detectQr(dec.imageData, null).then((qr) => {
          if (!qr || !qr.data) { stopForError(mount, 'missing_corners', 'file', { onPickFile: fileIn ? () => fileIn.click() : null }); return; }
          return runRead(ctx, qr.data, dec.frame, qr.corners, 'file');
        });
      })).catch(() => {
        stopForError(mount, 'load_failed', 'file', {});
      });
    }
    function startCamera() {
      if (!video || !navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) return;
      ensureReader().then((ctx) => navigator.mediaDevices.getUserMedia({ video: { facingMode: { ideal: 'environment' } }, audio: false }).then((s) => {
        stream = s;
        video.srcObject = s;
        video.hidden = false;
        if (stopBtn) stopBtn.hidden = false;
        return video.play();
      }).then(() => {
        const tick = () => {
          if (!stream) return;
          timer = setTimeout(tick, 250);
          if (video.readyState < 2) return;
          const cap = captureStreamFrame(video, ctx.reader);
          if (!cap) return;
          detectQr(cap.imageData, null).then((qr) => {
            if (!qr || !qr.data) return;
            runRead(ctx, qr.data, cap.frame, qr.corners, 'camera');
          });
        };
        tick();
      }).catch((e) => {
        const n = e && e.name;
        stopForError(mount, (n === 'NotAllowedError' || n === 'SecurityError') ? 'nocam_denied' : 'nocam_none', 'camera', {
          onPickFile: fileIn ? () => fileIn.click() : null,
        });
      }));
    }
    if (fileIn) fileIn.addEventListener('change', () => {
      const f = fileIn.files && fileIn.files[0];
      fileIn.value = '';
      readFile(f);
    });
    if (camBtn) camBtn.addEventListener('click', startCamera);
    if (stopBtn) stopBtn.addEventListener('click', clearEntry);
    if (form) form.addEventListener('submit', () => clearCanvases(form));
    document.addEventListener('visibilitychange', () => { if (document.hidden) clearEntry(); });
    window.addEventListener('pagehide', dispose);
    window.addEventListener('beforeunload', dispose);
    if (initial && initial.file) readFile(initial.file);
    else if (initial && initial.camera) startCamera();
  }

  function initPile(pileRoot, initial) {
    if (!pileRoot || pileRoot._mbPileInit) return;
    pileRoot._mbPileInit = true;
    const pBase = pileRoot.dataset.sheetsBase;
    const pFile = pileRoot.querySelector('[data-pile-file]');
    const pCam = pileRoot.querySelector('[data-pile-camera]');
    const pStop = pileRoot.querySelector('[data-pile-stop]');
    const pVideo = pileRoot.querySelector('[data-pile-video]');
    const qMount = pileRoot.querySelector('[data-pile-queue]');
    const rMount = pileRoot.querySelector('[data-pile-review]');
    let pStream = null;
    let pTimer = 0;
    let queue = null;
    let lastCode = '';
    let lastAt = 0;

    function stopCam() {
      if (pTimer) { clearTimeout(pTimer); pTimer = 0; }
      if (pStream) { pStream.getTracks().forEach((tr) => tr.stop()); pStream = null; }
      if (pVideo) { pVideo.srcObject = null; pVideo.hidden = true; }
      if (pStop) pStop.hidden = true;
    }
    function wipeAll() {
      stopCam();
      if (queue) queue.clear();
      if (rMount) { clearCanvases(rMount); rMount.replaceChildren(); }
      if (qMount) qMount.replaceChildren();
    }
    function openItem(ctx, id) {
      const item = queue.find(id);
      if (!item || !item.reading) return;
      mountReview(rMount, {
        reading: item.reading,
        entry: item.entry,
        sheetsBase: pBase,
        mode: 'review',
        onDrop() { queue.remove(id); refreshQueue(ctx); },
        onSaved() { queue.markSaved(id); refreshQueue(ctx); },
        onFailed() { queue.markFailed(id); refreshQueue(ctx); },
        onNext() {
          const next = queue.nextUnconfirmed(id);
          if (next) openItem(ctx, next.sheet.id);
          else { rMount.replaceChildren(); refreshQueue(ctx); }
        },
      });
    }
    function refreshQueue(ctx) {
      renderPileQueue(qMount, queue, {
        onOpen(id) { openItem(ctx, id); },
        onRemove(id) { queue.remove(id); refreshQueue(ctx); },
      });
    }
    function handlePileCode(ctx, code, frame, qrCorners, source) {
      queue = queue || new ctx.reader.PileQueue();
      const tr = readStrings();
      return fetch(`${pBase}/resolve`, {
        method: 'POST',
        credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code, include_entry: true }),
      }).then((r) => {
        if (r.status === 404) { stopForError(rMount, 'unknown', source, { t: tr }); return null; }
        if (!r.ok) throw new Error('resolve');
        return r.json();
      }).then((data) => {
        if (!data) return;
        if (data.form) {
          const isSlip = data.form.kind === 'behaviour_slip';
          showStopCard(rMount, {
            code: data.form.kind,
            t: tr,
            title: tr[isSlip ? 'paper-photo-slip-title' : 'paper-photo-request-title'],
            body: fmt(tr[isSlip ? 'paper-photo-slip-body' : 'paper-photo-request-body'], { teacher: data.form.teacher || '' }),
            linkHref: data.form_url,
            linkLabel: tr['paper-photo-open-form'],
          });
          return;
        }
        if (!data.sheet || !data.entry) return;
        const sh = data.sheet;
        const entry = data.entry;
        const pageNum = data.page || 1;
        if (sh.layout > ctx.reader.SUPPORTED_MAX_LAYOUT) { stopForError(rMount, 'layout_new', source, { t: tr, manualHref: data.entry_url }); return; }
        return fetch(`${pBase}/check-in.json`, {
          method: 'POST',
          credentials: 'same-origin',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ code }),
        }).then((r) => { if (!r.ok) throw new Error('checkin'); return r.json(); }).then(() => {
          const printed = entry.printed_students || [];
          const pageSize = entry.page_size || printed.length || 20;
          const pupilCount = sh.kind === 'availability' ? 7 : Math.min(pageSize, Math.max(0, printed.length - (pageNum - 1) * pageSize));
          const out = ctx.reader.readSheet(sh.kind, frame, qrCorners || [], ctx.layout, {
            dayCount: sh.kind === 'attendance' ? (entry.sessions || []).length : 1,
            pupilCount,
            pageNumber: pageNum,
            printedStudents: printed,
            sessionIds: (entry.sessions || []).map((s) => s.id),
            extractCrops: true,
          });
          if (!out.ok) {
            showStopCard(rMount, { code: out.error, body: tr['paper-photo-check-in-only-code'], t: tr });
            return;
          }
          const reading = { sheetId: sh.id, number: sh.number, kind: sh.kind, layout: sh.layout, totalPages: sh.pages || 1, pages: {}, createdAtMs: Date.now() };
          reading.pages[pageNum] = out.page;
          const pending = out.page.answers.filter((a) => !a.confirmed).length;
          const hw = Object.keys(out.page.handwritingCrops || {}).length;
          queue.addOrUpdate({ sheet: sh, entry, reading, pendingCount: pending, handwritingCount: hw, state: queue.stateFor(pending, hw) });
          refreshQueue(ctx);
          if (source === 'file') showStopCard(rMount, { code: 'next', body: tr['paper-photo-pile-next'], t: tr });
        });
      }).catch(() => {
        stopForError(rMount, navigator.onLine ? 'reading_error' : 'offline', source, { t: tr });
      });
    }
    function readFile(f) {
      if (!f) return;
      ensureReader().then((ctx) => ctx.reader.decodeImageFile(f).then((dec) => {
        if (!dec.ok) { stopForError(rMount, dec.error, 'file', {}); return; }
        return detectQr(dec.imageData, null).then((qr) => {
          if (!qr || !qr.data) { stopForError(rMount, 'missing_corners', 'file', {}); return; }
          return handlePileCode(ctx, qr.data, dec.frame, qr.corners, 'file');
        });
      })).catch(() => {
        stopForError(rMount, 'load_failed', 'file', {});
      });
    }
    function startCamera() {
      if (!pVideo || !navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) return;
      ensureReader().then((ctx) => navigator.mediaDevices.getUserMedia({ video: { facingMode: { ideal: 'environment' } }, audio: false }).then((s) => {
        pStream = s;
        pVideo.srcObject = s;
        pVideo.hidden = false;
        if (pStop) pStop.hidden = false;
        return pVideo.play();
      }).then(() => {
        const tick = () => {
          if (!pStream) return;
          pTimer = setTimeout(tick, 250);
          if (pVideo.readyState < 2) return;
          const cap = captureStreamFrame(pVideo, ctx.reader);
          if (!cap) return;
          detectQr(cap.imageData, null).then((qr) => {
            if (!qr || !qr.data) return;
            const now = Date.now();
            if (qr.data === lastCode && now - lastAt < 4000) return;
            lastCode = qr.data;
            lastAt = now;
            handlePileCode(ctx, qr.data, cap.frame, qr.corners, 'camera');
          });
        };
        tick();
      }).catch(() => stopForError(rMount, 'nocam_denied', 'camera', {})));
    }
    if (pFile) pFile.addEventListener('change', () => {
      const f = pFile.files && pFile.files[0];
      pFile.value = '';
      readFile(f);
    });
    if (pCam) pCam.addEventListener('click', startCamera);
    if (pStop) pStop.addEventListener('click', stopCam);
    document.addEventListener('visibilitychange', () => { if (document.hidden) stopCam(); });
    window.addEventListener('pagehide', wipeAll);
    window.addEventListener('beforeunload', wipeAll);
    if (initial && initial.file) readFile(initial.file);
    else if (initial && initial.camera) startCamera();
  }

  const api = {
    loadScript,
    ensureReader,
    ensureQrDecoder,
    detectQr,
    readStrings,
    fmt,
    el,
    renderCropCanvas,
    clearCanvases,
    showStopCard,
    stopForError,
    mountReview,
    renderPileQueue,
    applyReadingToForm,
    initEntry,
    initPile,
  };
  if (root) root.MBSheetReview = api;
})(typeof window !== 'undefined' ? window : globalThis);
