/* Manbitna import island (feature 002 T081; research R10). No dependencies, no build step.
   Reads the chosen roster in the browser (the Worker never parses a file) and sends canonical rows:
   - CSV in UTF-8 (BOM stripped) or Windows-1256 (chosen when strict UTF-8 fails); the delimiter
     (, ; or tab) is read from the header line.
   - XLSX, first sheet of the workbook, through DecompressionStream. Date-formatted cells become ISO
     text; any other number is passed on as text (the server flags it if it lands in a date column).
   - Each column is suggested a field from its header (Arabic, French, English); the person confirms.
     The mapping is remembered in localStorage as a convenience only.
   - Rows go up in chunks of 50 (PUT is idempotent), then analyse; on the batch page the apply loop
     calls apply until the batch is completed. Closing the tab is safe: the button resumes.
   The parsers are also exposed as window.mbImport for the parity test against the Kotlin ones
   (tests/e2e/students/import-parser.spec.ts, tools/seed/fixtures/roster-sample*). */
(() => {
  'use strict';

  const ASCII = (s) => s.replace(/[٠-٩۰-۹]/g, (c) => String(c.charCodeAt(0) & 15));
  const MAX_ROWS = 2000;
  const CHUNK = 50;

  // ---------------------------------------------------------------- CSV
  const decode = (bytes) => {
    try {
      return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
    } catch (_) {
      return new TextDecoder('windows-1256').decode(bytes);
    }
  };

  const csv = (text) => {
    if (text.charCodeAt(0) === 0xfeff) text = text.slice(1);
    const nl = text.search(/[\r\n]/);
    const head = nl < 0 ? text : text.slice(0, nl);
    const d = [',', ';', '\t'].map((c) => [head.split(c).length, c]).sort((a, b) => b[0] - a[0])[0][1];
    const out = [];
    let r = [];
    let f = '';
    let q = false;
    for (let i = 0; i < text.length; i++) {
      const c = text[i];
      if (q) {
        if (c !== '"') f += c;
        else if (text[i + 1] === '"') (f += '"'), i++;
        else q = false;
      } else if (c === '"' && f === '') q = true;
      else if (c === d) (r.push(f), (f = ''));
      else if (c === '\n' || c === '\r') {
        if (c === '\r' && text[i + 1] === '\n') i++;
        r.push(f);
        out.push(r);
        r = [];
        f = '';
      } else f += c;
    }
    if (f || r.length) (r.push(f), out.push(r));
    return out.map((c, i) => ({ n: i + 1, c }));
  };

  // ---------------------------------------------------------------- XLSX
  const inflate = (data) =>
    new Response(new Blob([data]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer();

  const unzip = (buf) => {
    const v = new DataView(buf);
    const u = new Uint8Array(buf);
    let e = u.length - 22;
    while (e >= 0 && v.getUint32(e, true) !== 0x06054b50) e--;
    if (e < 0) throw new Error('zip');
    const files = {};
    const td = new TextDecoder();
    let n = v.getUint16(e + 10, true);
    let p = v.getUint32(e + 16, true);
    for (; n--; p += 46 + v.getUint16(p + 28, true) + v.getUint16(p + 30, true) + v.getUint16(p + 32, true)) {
      files[td.decode(u.subarray(p + 46, p + 46 + v.getUint16(p + 28, true)))] = [
        v.getUint16(p + 10, true),
        v.getUint32(p + 20, true),
        v.getUint32(p + 42, true),
      ];
    }
    return async (name) => {
      const f = files[name];
      if (!f) return null;
      const s = f[2] + 30 + v.getUint16(f[2] + 26, true) + v.getUint16(f[2] + 28, true);
      const raw = u.subarray(s, s + f[1]);
      return td.decode(f[0] ? await inflate(raw) : raw);
    };
  };

  const xml = (s) => new DOMParser().parseFromString(s, 'application/xml');
  const all = (d, tag) => Array.from(d.getElementsByTagName(tag));

  const xlsx = async (buf) => {
    const get = await unzip(buf);
    const first = all(xml(await get('xl/workbook.xml')), 'sheet')[0];
    const rel = all(xml(await get('xl/_rels/workbook.xml.rels')), 'Relationship').find(
      (r) => r.getAttribute('Id') === first.getAttribute('r:id'),
    );
    const target = rel.getAttribute('Target').replace(/^\//, '');
    const sheet = xml(await get(target.startsWith('xl/') ? target : `xl/${target}`));
    const shared = (await get('xl/sharedStrings.xml'))
      ? all(xml(await get('xl/sharedStrings.xml')), 'si').map(text)
      : [];
    const sty = xml((await get('xl/styles.xml')) || '<a/>');
    const fmt = {};
    all(sty, 'numFmt').forEach((f) => (fmt[f.getAttribute('numFmtId')] = f.getAttribute('formatCode')));
    const isDate = (id) =>
      (id >= 14 && id <= 22) ||
      (id >= 45 && id <= 47) ||
      (fmt[id] !== undefined && /[dmy]/i.test(fmt[id].replace(/"[^"]*"|\[[^\]]*\]|\\./g, '')));
    const xfs = Array.from((sty.getElementsByTagName('cellXfs')[0] || { children: [] }).children).map((x) =>
      isDate(+x.getAttribute('numFmtId')),
    );
    return all(sheet, 'row').map((row, k) => {
      const c = [];
      for (const cell of Array.from(row.children)) {
        const col = cell
          .getAttribute('r')
          .replace(/\d+/g, '')
          .split('')
          .reduce((n, ch) => n * 26 + ch.charCodeAt(0) - 64, 0) - 1;
        const t = cell.getAttribute('t');
        const val = cell.getElementsByTagName('v')[0];
        const v = val ? val.textContent : '';
        if (t === 's') c[col] = shared[+v] || '';
        else if (t === 'inlineStr') c[col] = text(cell);
        else if (t === 'e') c[col] = '';
        else if (t || !v || !xfs[+(cell.getAttribute('s') || 0)]) c[col] = v;
        else c[col] = new Date(Date.UTC(1899, 11, 30) + Math.floor(+v) * 864e5).toISOString().slice(0, 10);
      }
      return { n: +row.getAttribute('r') || k + 1, c: Array.from(c, (x) => x || '') };
    });
  };

  const text = (el) =>
    all(el, 't')
      .filter((t) => t.parentNode.nodeName !== 'rPh')
      .map((t) => t.textContent)
      .join('');

  /** The file as a header and rows `{n, c}` (n is the spreadsheet row). */
  const readFile = async (file) => {
    const buf = await file.arrayBuffer();
    const isXlsx = new Uint8Array(buf, 0, 2).join() === '80,75';
    const grid = (isXlsx ? await xlsx(buf) : csv(decode(new Uint8Array(buf)))).filter((r) =>
      r.c.some((x) => x.trim() !== ''),
    );
    if (!grid.length) throw new Error('empty');
    return {
      format: isXlsx ? 'xlsx' : 'csv',
      header: grid[0].c.map((x) => x.trim()),
      rows: grid.slice(1).map((r) => ({ n: r.n, c: r.c.map((x) => x.trim()) })),
    };
  };

  // ---------------------------------------------------------------- mapping
  const words = (h) =>
    ASCII(h)
      .toLowerCase()
      .replace(/[أإآ]/g, 'ا')
      .replace(/ى/g, 'ي')
      .replace(/ة/g, 'ه')
      .normalize('NFD')
      .replace(/[̀-ͯؐ-ًؚ-ٟـ]/g, '')
      .replace(/[^a-z0-9؀-ۿ]+/g, ' ')
      .trim()
      .split(' ');

  const KEYS = [
    ['g.phone', 'هاتف الهاتف جوال الجوال موبايل tel telephone phone mobile portable gsm whatsapp واتساب'],
    ['g.email', 'بريد البريد ايميل الايميل email mail courriel'],
    ['g.relationship', 'صله القرابه قرابه علاقه relation relationship lien parente'],
    ['g.is_payer', 'دافع الدافع payer payeur'],
    ['s.adult_learner', 'بالغ بالغون adult adulte'],
    ['s.school_number', 'رقم الرقم num numero no id matricule n'],
    ['s.date_of_birth', 'الميلاد ميلاد birth birthdate dob naissance ne nee birthday'],
    ['s.sex', 'الجنس جنس sex sexe gender genre'],
    ['s.enrolled_on', 'التسجيل تسجيل الالتحاق enrolment enrollment inscription enrolled'],
    ['s.group', 'المجموعه مجموعه الفوج فوج القسم قسم الصف صف الحلقه حلقه group groupe class classe'],
    ['*.name', 'اسم الاسم name nom prenom الطالب التلميذ student eleve'],
  ].map(([k, w]) => [k, w.split(' ')]);
  const GUARDIAN = 'ولي الولي اولياء الاب الام اب ام parent parents guardian tuteur pere mere father mother'.split(' ');
  const LATIN = 'اللاتيني لاتيني latin latine'.split(' ');
  const NTH = [['ثاني الثاني ثانيه الثانيه second deuxieme 2eme', 2], ['ثالث الثالث ثالثه الثالثه third troisieme 3eme', 3]];

  /** `{columnIndex: 's.name_ar' | 'g2.phone' | ...}` from the header; each field is claimed once. */
  const suggest = (header) => {
    const map = {};
    const taken = {};
    header.forEach((h, i) => {
      const w = words(h);
      const has = (list) => w.some((x) => list.includes(x));
      const hit = KEYS.find(([, list]) => has(list));
      if (!hit) return;
      let key = hit[0];
      if (key === '*.name') {
        const guardian = has(GUARDIAN);
        const latin = has(LATIN) || (/[a-z]/i.test(h) && !/[؀-ۿ]/.test(h));
        key = `${guardian ? 'g' : 's'}.name_${latin ? 'latin' : 'ar'}`;
      }
      if (key.startsWith('g.')) {
        const nth = NTH.find(([list]) => has(list.split(' ')));
        const digit = (ASCII(h).match(/[123]/) || [])[0];
        key = `g${nth ? nth[1] : digit || 1}.${key.slice(2)}`;
      }
      if (!taken[key]) (taken[key] = 1), (map[i] = key);
    });
    return map;
  };

  /** Canonical rows (text values only, empty values left out) from rows and a mapping. */
  const toRows = (rows, map) =>
    rows.map((r) => {
      const row = { row_no: r.n, student: {}, guardians: [] };
      const slots = {};
      for (const [i, key] of Object.entries(map)) {
        const v = (r.c[i] || '').trim();
        if (!v) continue;
        const [who, field] = key.split('.');
        if (who === 's') row.student[field] = v;
        else (slots[who] = slots[who] || {})[field] = v;
      }
      for (const k of Object.keys(slots).sort()) row.guardians.push(slots[k]);
      return row;
    });

  window.mbImport = { readFile, suggest, toRows };

  // ---------------------------------------------------------------- the pages
  const store = {
    get: (k) => {
      try {
        return JSON.parse(localStorage.getItem(k));
      } catch (_) {
        return null;
      }
    },
    set: (k, v) => {
      try {
        localStorage.setItem(k, JSON.stringify(v));
      } catch (_) {
        /* a convenience only */
      }
    },
  };

  const send = async (method, url, body) => {
    const res = await fetch(url, {
      method,
      headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    let json = null;
    try {
      json = await res.json();
    } catch (_) {
      /* not JSON: a page error */
    }
    if (!res.ok) throw Object.assign(new Error(String((json && json.code) || res.status)), {
      code: json && json.code,
      requestId: res.headers.get('X-Request-ID'),
      status: res.status,
    });
    return json;
  };

  const start = (root) => {
    const $ = (s) => root.querySelector(s);
    const base = root.dataset.base;
    const say = (key, args) => {
      const out = $('[data-import-status]');
      let t = root.dataset[key] || '';
      const arab = root.dataset.digitsStyle === 'arab';
      for (const k in args || {}) t = t.replace(`{${k}}`, arab ? String(args[k]).replace(/[0-9]/g, (c) => '٠١٢٣٤٥٦٧٨٩'[c]) : args[k]);
      out.textContent = t;
    };
    const fail = (e) => {
      const el = $('[data-import-error]');
      el.textContent = root.dataset[`err${e && e.code === 'import_open_exists' ? 'Open' : e && e.code === 'import_too_large' ? 'Large' : e && e.code === 'import_unreadable' ? 'Unreadable' : 'Failed'}`];
      el.hidden = false;
      el.dataset.reportManaged = '';
      window.mbReportFeedback?.(e?.code || 'import_failed', 'import', {
        requestId: e?.requestId,
        status: e?.status,
      });
      root.querySelectorAll('button[data-import-start]').forEach((b) => b.removeAttribute('aria-disabled'));
    };

    // Upload page.
    const input = $('input[type=file]');
    if (input) {
      let file;
      let data;
      // The mapping the person chose, remembered for the next file with the same headings.
      const collect = () => {
        const map = {};
        root.querySelectorAll('select[data-map]').forEach((sel) => {
          if (sel.value !== '') map[sel.value] = sel.dataset.map;
        });
        store.set(`mb-import-map:${data.header.join('|')}`, map);
        return map;
      };
      root.addEventListener('change', (e) => data && e.target.matches('select[data-map]') && collect());
      input.addEventListener('change', async () => {
        $('[data-import-error]').hidden = true;
        $('[data-import-mapping]').hidden = true;
        file = input.files && input.files[0];
        if (!file) return;
        // A page may restrict the files it takes (the demo takes only its sample rosters); the
        // server refuses any other file too.
        const only = root.dataset.onlyFiles;
        if (only && !only.split('|').includes(file.name)) {
          const el = $('[data-import-error]');
          el.textContent = root.dataset.errOnlyFiles || '';
          el.hidden = false;
          return;
        }
        try {
          data = await readFile(file);
          if (!data.rows.length) throw new Error('empty');
        } catch (_) {
          return fail({ code: 'import_unreadable' });
        }
        if (data.rows.length > MAX_ROWS) return fail({ code: 'import_too_large' });
        const sig = `mb-import-map:${data.header.join('|')}`;
        const map = store.get(sig) || suggest(data.header);
        root.querySelectorAll('select[data-map]').forEach((sel) => {
          sel.replaceChildren(new Option('—', ''));
          data.header.forEach((h, i) => sel.add(new Option(h || String(i + 1), String(i))));
          const col = Object.keys(map).find((i) => map[i] === sel.dataset.map);
          sel.value = col === undefined ? '' : col;
        });
        say('msgRead', { n: data.rows.length });
        $('[data-import-mapping]').hidden = false;
      });
      $('[data-import-start]').addEventListener('click', async (e) => {
        e.preventDefault();
        if (!data || e.currentTarget.getAttribute('aria-disabled') === 'true') return;
        const rows = toRows(data.rows, collect());
        const bar = $('[data-import-bar]');
        e.currentTarget.setAttribute('aria-disabled', 'true');
        bar.max = rows.length;
        bar.hidden = false;
        try {
          const batch = await send('POST', `${base}/batches`, {
            file_name: file.name.slice(0, 200),
            source_format: data.format,
            date_format: $('[name=date_format]').value,
            rows_expected: rows.length,
          });
          for (let i = 0; i * CHUNK < rows.length; i++) {
            await send('PUT', `${base}/${batch.batch_id}/chunks/${i}`, { rows: rows.slice(i * CHUNK, (i + 1) * CHUNK) });
            bar.value = Math.min(rows.length, (i + 1) * CHUNK);
            say('msgUpload', { done: bar.value, total: rows.length });
          }
          say('msgAnalyse');
          await send('POST', `${base}/${batch.batch_id}/analyse`);
          location.href = `${base}/${batch.batch_id}`;
        } catch (err) {
          fail(err);
        }
      });
    }

    // Batch page: the apply loop (also resumes a batch left half done).
    const apply = $('[data-import-apply]');
    if (apply) {
      const run = async () => {
        apply.setAttribute('aria-disabled', 'true');
        const bar = $('[data-import-bar]');
        bar.hidden = false;
        try {
          for (;;) {
            const b = await send('POST', apply.dataset.url);
            bar.max = b.rows_expected;
            bar.value = b.rows_applied;
            say('msgApply', { done: b.rows_applied, total: b.rows_expected });
            if (b.status !== 'applying') return location.reload();
          }
        } catch (err) {
          fail(err);
          apply.removeAttribute('aria-disabled');
        }
      };
      apply.addEventListener('click', (e) => {
        e.preventDefault();
        if (apply.getAttribute('aria-disabled') !== 'true') run();
      });
      if (apply.dataset.auto) run();
    }
  };

  const init = () => document.querySelectorAll('[data-import]').forEach(start);
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
