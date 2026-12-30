// Unified web scanner (027 FR-014-FR-023, 063 FR-001-FR-025). Finds a QR in camera frames or chosen images
// and posts only its text. Sheet reading runs in browser memory via lazy-loaded modules; images never upload.
(function () {
  'use strict';
  var root = document.querySelector('[data-scan]');
  if (!root) return;
  var q = function (s) { return root.querySelector(s); };
  var video = q('[data-scan-video]'), card = q('[data-scan-placeholder]');
  var startBtn = q('[data-scan-start]'), stopBtn = q('[data-scan-stop]');
  var cameraWrap = q('[data-scan-camera-wrap]'), camera = q('[data-scan-camera]');
  var slot = q('[data-scan-result]'), status = q('[data-scan-status]');
  var sound = q('[data-scan-sound]'), soundLabel = q('[data-scan-sound-label]');
  var fileInput = q('[data-scan-file]'), srMount = q('[data-sr-mount]');
  if (!video || !startBtn) return;
  var t = root.dataset;
  var sheetResolve = t.sheetResolve || '';
  var sheetsBase = t.sheetsBase || '';
  var stream = null, detector = null, decoder = null, timer = 0, canvas = null, audio = null;
  var busy = false, paused = false, lastCode = '', lastAt = 0, pendingCode = null;
  var activeReading = null, steady = null, reviewReady = null, lastSheetCode = '';

  function uuid() {
    if (window.crypto && crypto.randomUUID) return crypto.randomUUID();
    var b = crypto.getRandomValues(new Uint8Array(16));
    b[6] = (b[6] & 15) | 64; b[8] = (b[8] & 63) | 128;
    var h = Array.prototype.map.call(b, function (x) { return ('0' + x.toString(16)).slice(-2); }).join('');
    return h.replace(/^(.{8})(.{4})(.{4})(.{4})(.{12})$/, '$1-$2-$3-$4-$5');
  }
  function say(text) {
    var line = document.createElement('p');
    line.className = 'scan-note t-small';
    line.textContent = text;
    slot.replaceChildren(line);
  }
  function beep(ok) {
    if (!sound || sound.getAttribute('aria-pressed') !== 'true') return;
    try {
      audio = audio || new (window.AudioContext || window.webkitAudioContext)();
      var o = audio.createOscillator(), g = audio.createGain();
      o.frequency.value = ok ? 880 : 220; g.gain.value = 0.1;
      o.connect(g); g.connect(audio.destination); o.start(); o.stop(audio.currentTime + 0.12);
    } catch (e) { /* sound is optional */ }
  }
  function live(on) { video.hidden = !on; if (card) card.hidden = on; }
  function net(on) {
    if (!status) return;
    status.dataset.state = on ? 'online' : 'offline';
    status.querySelector('[data-scan-online]').textContent = on ? t.tOnline : t.tOfflineState;
    status.querySelector('use').setAttribute('href', on ? '#i-circle-check' : '#i-wifi-off');
  }
  function clearActiveReading() {
    if (activeReading && window.MBSheetReader) window.MBSheetReader.disposeReading(activeReading);
    activeReading = null;
    if (srMount && window.MBSheetReview) { window.MBSheetReview.clearCanvases(srMount); srMount.replaceChildren(); }
    if (steady) steady.reset();
  }
  function stop(message) {
    clearTimeout(timer);
    if (stream) stream.getTracks().forEach(function (tr) { tr.stop(); });
    stream = null; video.srcObject = null;
    if (canvas) { canvas.width = 0; canvas.height = 0; }
    live(false); stopBtn.hidden = true; startBtn.hidden = false;
    if (message) say(message);
  }
  function loadScript(src) {
    return new Promise(function (resolve, reject) {
      var s = document.createElement('script');
      var nonce = document.querySelector('script[nonce]');
      if (nonce) s.setAttribute('nonce', nonce.nonce || nonce.getAttribute('nonce'));
      s.src = src; s.onload = resolve; s.onerror = reject;
      document.head.appendChild(s);
    });
  }
  function loadDecoder() {
    if (window.MBQrDecode) return Promise.resolve(window.MBQrDecode);
    return loadScript('/js/vendor/qr-decode.js').then(function () {
      if (!window.MBQrDecode) throw new Error('qr');
      return window.MBQrDecode;
    });
  }
  function loadReview() {
    if (reviewReady) return reviewReady;
    reviewReady = (window.MBSheetReview ? Promise.resolve() : loadScript('/js/sheet-review.js'))
      .then(function () { return window.MBSheetReview.ensureReader(); })
      .then(function (ctx) { return { review: window.MBSheetReview, reader: ctx.reader, layout: ctx.layout }; })
      .catch(function (e) { reviewReady = null; throw e; });
    return reviewReady;
  }
  function sheetLink(code) {
    var trimmed = code ? code.trim() : '';
    return sheetResolve && trimmed && !trimmed.startsWith('mbc1:') ? /\/p\/[A-Za-z0-9_-]{47}$/.exec(trimmed) : null;
  }
  function read() {
    if (detector) {
      return detector.detect(video).then(function (r) {
        if (!r.length) return { data: '', corners: null };
        var pts = r[0].cornerPoints;
        return { data: r[0].rawValue || '', corners: pts && pts.length === 4 ? pts : null };
      });
    }
    var w = Math.min(video.videoWidth, 640), h = Math.round(w * video.videoHeight / video.videoWidth);
    if (!w || !h) return Promise.resolve({ data: '', corners: null });
    canvas = canvas || document.createElement('canvas');
    canvas.width = w; canvas.height = h;
    var ctx = canvas.getContext('2d', { willReadFrequently: true });
    ctx.drawImage(video, 0, 0, w, h);
    var img = ctx.getImageData(0, 0, w, h);
    if (window.MBQrDecodeWithLocation) {
      var found = window.MBQrDecodeWithLocation(img);
      return Promise.resolve(found || { data: '', corners: null });
    }
    return Promise.resolve({ data: decoder(img) || '', corners: null });
  }
  function processSheet(code, frame, qrCorners, source) {
    if (!navigator.onLine) {
      loadReview().then(function (m) { m.review.stopForError(srMount, 'offline', source, {}); }).catch(function () { say(t.tOffline); });
      return Promise.resolve();
    }
    return loadReview().then(function (m) {
      var rv = m.review, rd = m.reader, tr = rv.readStrings();
      rv.showStopCard(srMount, { code: 'loading', body: tr['paper-photo-sheet-progress'], t: tr });
      return fetch(sheetResolve, {
        method: 'POST', credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code: code, include_entry: true }),
      }).then(function (res) {
        if (res.status === 404) { rv.stopForError(srMount, 'unknown', source, { t: tr }); return null; }
        if (!res.ok) throw new Error('resolve');
        return res.json();
      }).then(function (data) {
        if (!data) return;
        if (data.form) {
          var isSlip = data.form.kind === 'behaviour_slip';
          rv.showStopCard(srMount, {
            code: data.form.kind, t: tr,
            title: tr[isSlip ? 'paper-photo-slip-title' : 'paper-photo-request-title'],
            body: rv.fmt(tr[isSlip ? 'paper-photo-slip-body' : 'paper-photo-request-body'], { teacher: data.form.teacher || '' }),
            linkHref: data.form_url, linkLabel: tr['paper-photo-open-form'],
          });
          stop(); return;
        }
        var sheet = data.sheet, entry = data.entry, pageNum = data.page || 1;
        if (sheet.state === 'replaced') {
          rv.showStopCard(srMount, {
            code: 'replaced', t: tr, title: tr['paper-photo-replaced-title'],
            body: rv.fmt(tr['paper-photo-replaced-body'], { number: sheet.replaced_by_number || '', date: sheet.replaced_on || '' }),
            linkHref: sheet.replaced_by ? (sheetsBase + '/' + sheet.replaced_by) : data.entry_url,
            linkLabel: rv.fmt(tr['paper-photo-open-sheet'], { number: sheet.replaced_by_number || sheet.number }),
          });
          stop(); return;
        }
        if (sheet.layout > rd.SUPPORTED_MAX_LAYOUT) { rv.stopForError(srMount, 'layout_new', source, { t: tr, manualHref: data.entry_url }); stop(); return; }
        if (!m.layout.sheets[sheet.kind]) { rv.stopForError(srMount, 'layout_old', source, { t: tr, manualHref: data.entry_url }); stop(); return; }
        var dayCount = sheet.kind === 'attendance' ? (entry.sessions || []).length : 1;
        var printed = entry.printed_students || [];
        var pageSize = entry.page_size || printed.length || 20;
        var pupilCount = sheet.kind === 'availability' ? 7 : Math.min(pageSize, Math.max(0, printed.length - (pageNum - 1) * pageSize));
        var t0 = performance.now();
        var out = rd.readSheet(sheet.kind, frame, qrCorners || [], m.layout, {
          dayCount: dayCount, pupilCount: pupilCount, pageNumber: pageNum,
          printedStudents: printed, sessionIds: (entry.sessions || []).map(function (s) { return s.id; }), extractCrops: true,
        });
        if (!out.ok) {
          if (source === 'camera') lastCode = '';
          rv.stopForError(srMount, out.error, source, {
            t: tr, title: rv.fmt(tr['paper-photo-sheet-named'], { number: sheet.number, title: sheet.title, teacher: sheet.teacher }),
            manualHref: data.entry_url,
            onPickFile: fileInput ? function () { fileInput.click(); } : null,
            onCamera: function () { start(); },
          });
          return;
        }
        if (source === 'camera') {
          steady = steady || new rd.SteadinessTracker();
          if (!steady.isSteady(out.corners640, performance.now() - t0)) {
            lastCode = '';
            say(rv.fmt(tr['paper-photo-sheet-named'], { number: sheet.number, title: sheet.title, teacher: sheet.teacher }));
            return;
          }
        }
        stop();
        var duplicate = null;
        if (activeReading && activeReading.sheetId === sheet.id) {
          if (activeReading.pages[pageNum] && !Object.values(activeReading.pages[pageNum].answers).some(function (a) { return a.status === 'unread'; })) duplicate = pageNum;
          rd.rescanMerge(activeReading, out.page);
        } else {
          clearActiveReading();
          activeReading = { sheetId: sheet.id, number: sheet.number, kind: sheet.kind, layout: sheet.layout, totalPages: sheet.pages || 1, pages: {}, createdAtMs: Date.now() };
          activeReading.pages[pageNum] = out.page;
        }
        lastSheetCode = code;
        rv.mountReview(srMount, {
          reading: activeReading, entry: entry, sheetsBase: sheetsBase, manualHref: data.entry_url, duplicatePage: duplicate, mode: 'summary', t: tr,
          onRescan: function () { if (fileInput) fileInput.click(); else start(); },
          onDrop: function () { clearActiveReading(); },
          onSaved: function () { activeReading = null; },
        });
      });
    }).catch(function () {
      if (srMount && window.MBSheetReview) window.MBSheetReview.stopForError(srMount, 'load_failed', source, {});
      else say(t.tPending);
    });
  }
  function tick() {
    if (!stream) return;
    timer = setTimeout(tick, 150);
    if (busy || paused || video.readyState < 2) return;
    read().then(function (hit) {
      var code = hit && hit.data;
      if (!code || busy || paused || !stream) return;
      var now = Date.now();
      if (code === lastCode && now - lastAt < 4000) { lastAt = now; return; }
      lastCode = code; lastAt = now;
      if (!navigator.onLine) { say(t.tOffline); return; }
      var sh = sheetLink(code);
      if (sh && srMount) {
        var fw = video.videoWidth, fh = video.videoHeight;
        var cap = document.createElement('canvas');
        cap.width = fw; cap.height = fh;
        var cctx = cap.getContext('2d', { willReadFrequently: true });
        cctx.drawImage(video, 0, 0, fw, fh);
        var img = cctx.getImageData(0, 0, fw, fh);
        cap.width = 0; cap.height = 0;
        var sx = hit.corners && !detector ? fw / Math.min(fw, 640) : 1;
        var sy = hit.corners && !detector ? fh / Math.round(Math.min(fw, 640) * fh / fw) : 1;
        var initialCorners = hit.corners ? hit.corners.map(function (p) { return { x: p.x * sx, y: p.y * sy }; }) : null;
        busy = true;
        loadReview().then(function (m) {
          var cornersP = initialCorners ? Promise.resolve(initialCorners) : m.review.ensureQrDecoder().then(function (dec) {
            var found = dec(img);
            return found && found.corners ? found.corners : [];
          });
          return cornersP.then(function (corners) {
            var frame = { width: fw, height: fh, y: m.reader.rgbaToLuma(img.data, fw, fh) };
            return processSheet(sh[0], frame, corners, 'camera');
          });
        }).finally(function () { busy = false; });
        return;
      }
      submit(code, '', uuid());
    }).catch(function () { /* skip unreadable frame */ });
  }
  function handleFile(file) {
    if (!file || !srMount) return;
    stop();
    loadReview().then(function (m) {
      return m.reader.decodeImageFile(file).then(function (dec) {
        if (!dec.ok) { m.review.stopForError(srMount, dec.error, 'file', { onPickFile: function () { fileInput.click(); }, onCamera: start }); return; }
        return m.review.detectQr(dec.imageData, null).then(function (qr) {
          if (!qr || !qr.data) { m.review.stopForError(srMount, 'missing_corners', 'file', { onPickFile: function () { fileInput.click(); }, onCamera: start }); return; }
          var sh = sheetLink(qr.data);
          if (sh) return processSheet(sh[0], dec.frame, qr.corners, 'file');
          if (!navigator.onLine) { say(t.tOffline); return; }
          submit(qr.data, '', uuid());
        });
      });
    }).catch(function () { say(t.tPending); }).finally(function () { fileInput.value = ''; });
  }
  function submit(code, choice, scanId) {
    busy = true;
    var body = new URLSearchParams({ scan_id: scanId, code: code });
    if (choice) body.set('session_id', choice);
    var ctl = window.AbortController ? new AbortController() : null;
    var to = setTimeout(function () { if (ctl) ctl.abort(); }, 8000);
    fetch(root.dataset.post, {
      method: 'POST', credentials: 'same-origin', body: body,
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' }, signal: ctl ? ctl.signal : undefined
    }).then(function (r) {
      clearTimeout(to);
      if (r.status === 404 || r.status === 401 || r.status === 403) { stop(); say(t.tStopped); throw 0; }
      if (!r.ok) throw new Error('status');
      return r.text();
    }).then(function (html) { pendingCode = null; show(html, code); })
      .catch(function (e) {
        clearTimeout(to);
        if (e === 0) { busy = false; return; }
        pendingCode = { code: code, choice: choice, id: scanId };
        paused = true; busy = false;
        var b = document.createElement('button');
        b.type = 'button'; b.className = 'btn'; b.dataset.variant = 'secondary'; b.textContent = t.tRetry;
        b.addEventListener('click', function () { paused = false; submit(pendingCode.code, pendingCode.choice, pendingCode.id); });
        say(t.tPending); slot.appendChild(b);
      });
  }
  function show(html, code) {
    var tpl = document.createElement('template');
    tpl.innerHTML = html;
    var res = tpl.content.firstElementChild;
    slot.replaceChildren(tpl.content);
    busy = false;
    if (!res) return;
    var o = res.dataset;
    if (o.stop) { stop(); return; }
    if (o.final === '0') {
      paused = true;
      var dlg = res.querySelector('dialog');
      var close = function () { if (dlg && dlg.open) dlg.close(); };
      var dismiss = function () { close(); slot.replaceChildren(); paused = false; lastAt = Date.now(); };
      res.querySelectorAll('[data-choice]').forEach(function (b) {
        b.addEventListener('click', function () { close(); paused = false; submit(code, b.dataset.choice, uuid()); });
      });
      var d = res.querySelector('[data-scan-dismiss]');
      if (d) d.addEventListener('click', dismiss);
      if (dlg) { dlg.addEventListener('cancel', function (e) { e.preventDefault(); dismiss(); }); if (dlg.showModal) dlg.showModal(); else dlg.setAttribute('open', ''); }
    } else {
      beep(o.tone === 'ok');
      if (o.outcome === 'accepted') document.body.dispatchEvent(new Event('scan-accepted'));
    }
  }
  function cameras() {
    if (!navigator.mediaDevices.enumerateDevices) return;
    navigator.mediaDevices.enumerateDevices().then(function (list) {
      var cams = list.filter(function (d) { return d.kind === 'videoinput'; });
      if (cams.length < 2) return;
      var current = stream && stream.getVideoTracks()[0] && stream.getVideoTracks()[0].getSettings().deviceId;
      camera.replaceChildren();
      cams.forEach(function (c, i) {
        var o = document.createElement('option');
        o.value = c.deviceId; o.textContent = c.label || String(i + 1); o.selected = c.deviceId === current;
        camera.appendChild(o);
      });
      cameraWrap.hidden = false;
    });
  }
  function start() {
    if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) { say(t.tUnsupported); return; }
    var video_ = camera.value ? { deviceId: { exact: camera.value } } : { facingMode: { ideal: 'environment' } };
    navigator.mediaDevices.getUserMedia({ video: video_, audio: false }).then(function (s) {
      stream = s; video.srcObject = s;
      return video.play();
    }).then(function () {
      live(true); stopBtn.hidden = false; startBtn.hidden = true;
      paused = false; busy = false; slot.replaceChildren(); cameras();
      if ('BarcodeDetector' in window) { detector = new BarcodeDetector({ formats: ['qr_code'] }); tick(); }
      else { return loadDecoder().then(function (d) { decoder = d; tick(); }); }
    }).catch(function (e) {
      stop();
      var name = e && e.name;
      if (srMount && sheetResolve && (name === 'NotAllowedError' || name === 'SecurityError' || name === 'NotFoundError' || name === 'OverconstrainedError')) {
        loadReview().then(function (m) {
          m.review.stopForError(srMount, (name === 'NotAllowedError' || name === 'SecurityError') ? 'nocam_denied' : 'nocam_none', 'camera', {
            onPickFile: fileInput ? function () { fileInput.click(); } : null,
          });
        }).catch(function () { say(t.tDenied); });
        return;
      }
      say(name === 'NotAllowedError' || name === 'SecurityError' ? t.tDenied
        : name === 'NotReadableError' || name === 'NotFoundError' || name === 'OverconstrainedError' ? t.tBusy : t.tUnsupported);
    });
  }

  startBtn.addEventListener('click', start);
  stopBtn.addEventListener('click', function () { stop(t.tStopped); });
  if (fileInput) fileInput.addEventListener('change', function () { if (fileInput.files && fileInput.files[0]) handleFile(fileInput.files[0]); });
  camera.addEventListener('change', function () { stop(); start(); });
  document.addEventListener('visibilitychange', function () { if (document.hidden) stop(); });
  window.addEventListener('pagehide', function () { stop(); clearActiveReading(); });
  window.addEventListener('beforeunload', clearActiveReading);
  window.addEventListener('offline', function () { net(false); });
  window.addEventListener('online', function () { net(true); });
  if (!navigator.onLine) net(false);
  if (sound) sound.addEventListener('click', function () {
    var on = sound.getAttribute('aria-pressed') !== 'true';
    sound.setAttribute('aria-pressed', on ? 'true' : 'false');
    if (soundLabel) soundLabel.textContent = on ? t.tSoundOn : t.tSoundOff;
  });
  void lastSheetCode;
})();
