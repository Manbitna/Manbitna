// Tiny loader for photo reading on sheet entry screens and pile check-in (feature 063, <= 3 KB gzip).
// Lazy-loads sheet-reader.js, sheet-review.js, qr-decode.js (as needed), and layout_v1.json on demand.
(function () {
  'use strict';

  function loadScript(src) {
    return new Promise(function (resolve, reject) {
      var s = document.createElement('script');
      var nonce = document.querySelector('script[nonce]');
      if (nonce) s.setAttribute('nonce', nonce.nonce || nonce.getAttribute('nonce'));
      s.src = src; s.onload = resolve; s.onerror = reject;
      document.head.appendChild(s);
    });
  }

  var loaded = null;
  function ensureAll() {
    if (loaded) return loaded;
    loaded = (window.MBSheetReview ? Promise.resolve() : loadScript('/js/sheet-review.js'))
      .then(function () { return window.MBSheetReview.ensureReader(); })
      .then(function (ctx) { return { review: window.MBSheetReview, reader: ctx.reader, layout: ctx.layout }; })
      .catch(function (e) { loaded = null; throw e; });
    return loaded;
  }

  function captureStreamFrame(video, reader) {
    var w = video.videoWidth, h = video.videoHeight;
    if (!w || !h) return null;
    var c = document.createElement('canvas');
    c.width = w; c.height = h;
    var ctx = c.getContext('2d', { willReadFrequently: true });
    ctx.drawImage(video, 0, 0, w, h);
    var img = ctx.getImageData(0, 0, w, h);
    c.width = 0; c.height = 0;
    return { imageData: img, frame: { width: w, height: h, y: reader.rgbaToLuma(img.data, w, h) } };
  }

  // Sheet entry screen mode (/office/sheets/{id}).
  var entryRoot = document.querySelector('[data-sheet-entry]');
  if (entryRoot) {
    var sheetId = entryRoot.dataset.sheetId;
    var sheetsBase = entryRoot.dataset.sheetsBase;
    var fileIn = entryRoot.querySelector('[data-se-file]');
    var camBtn = entryRoot.querySelector('[data-se-camera]');
    var stopBtn = entryRoot.querySelector('[data-se-stop]');
    var video = entryRoot.querySelector('[data-se-video]');
    var mount = entryRoot.querySelector('[data-sr-mount]');
    var form = document.querySelector('form[action$="/enter"]') || document.querySelector('main form[method="post"]');
    var stream = null, timer = 0, reading = null, cachedEntry = null;

    function clearEntry() {
      if (timer) { clearTimeout(timer); timer = 0; }
      if (stream) { stream.getTracks().forEach(function (tr) { tr.stop(); }); stream = null; }
      if (video) { video.srcObject = null; video.hidden = true; }
      if (stopBtn) stopBtn.hidden = true;
    }
    function dispose() {
      clearEntry();
      if (reading && window.MBSheetReader) window.MBSheetReader.disposeReading(reading);
      reading = null;
      if (window.MBSheetReview) {
        if (mount) { window.MBSheetReview.clearCanvases(mount); mount.replaceChildren(); }
        if (form) window.MBSheetReview.clearCanvases(form);
      }
    }
    function fetchEntry() {
      if (cachedEntry) return Promise.resolve(cachedEntry);
      return fetch(sheetsBase + '/' + sheetId + '/entry', { credentials: 'same-origin' })
        .then(function (r) { if (!r.ok) throw new Error('entry'); return r.json(); })
        .then(function (d) { cachedEntry = d; return d; });
    }
    function runRead(m, qrData, frame, qrCorners, source) {
      return Promise.all([
        fetchEntry(),
        fetch(sheetsBase + '/resolve', {
          method: 'POST', credentials: 'same-origin',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ code: qrData }),
        }).then(function (r) { return r.ok ? r.json() : {}; }).catch(function () { return {}; }),
      ]).then(function (pair) {
        var entry = pair[0], resolved = pair[1];
        var sheet = entry.sheet;
        var rv = m.review, rd = m.reader, tr = rv.readStrings();
        if (resolved.sheet && resolved.sheet.id !== sheet.id) { rv.stopForError(mount, 'unknown', source, { t: tr }); return false; }
        if (sheet.layout > rd.SUPPORTED_MAX_LAYOUT) { rv.stopForError(mount, 'layout_new', source, { t: tr }); return false; }
        var dayCount = sheet.kind === 'attendance' ? (entry.sessions || []).length : 1;
        var printed = entry.printed_students || [];
        var pageSize = entry.page_size || printed.length || 20;
        var pageNum = resolved.page || 1;
        var pupilCount = sheet.kind === 'availability' ? 7 : Math.min(pageSize, Math.max(0, printed.length - (pageNum - 1) * pageSize));
        var out = rd.readSheet(sheet.kind, frame, qrCorners || [], m.layout, {
          dayCount: dayCount, pupilCount: pupilCount, pageNumber: pageNum,
          printedStudents: printed, sessionIds: (entry.sessions || []).map(function (s) { return s.id; }), extractCrops: true,
        });
        if (!out.ok) {
          rv.stopForError(mount, out.error, source, { t: tr, onPickFile: fileIn ? function () { fileIn.click(); } : null });
          return false;
        }
        clearEntry();
        var duplicate = null;
        if (reading && reading.sheetId === sheet.id) {
          if (reading.pages[pageNum] && !reading.pages[pageNum].answers.some(function (a) { return a.status === 'unread'; })) duplicate = pageNum;
          rd.rescanMerge(reading, out.page);
        } else {
          reading = { sheetId: sheet.id, number: sheet.number, kind: sheet.kind, layout: sheet.layout, totalPages: sheet.pages || 1, pages: {}, createdAtMs: Date.now() };
          reading.pages[pageNum] = out.page;
        }
        rv.mountReview(mount, {
          reading: reading, entry: entry, sheetsBase: sheetsBase, duplicatePage: duplicate, mode: 'review', t: tr,
          onRescan: fileIn ? function () { fileIn.click(); } : null,
          onDrop: dispose,
          onApplyToForm: function (payload) {
            if (form) rv.applyReadingToForm(form, payload, tr);
            rd.disposeReading(reading); reading = null;
            rv.clearCanvases(mount); mount.replaceChildren();
            if (form) form.scrollIntoView({ behavior: 'smooth', block: 'start' });
          },
        });
        return true;
      });
    }
    if (fileIn) fileIn.addEventListener('change', function () {
      var f = fileIn.files && fileIn.files[0];
      if (!f) return;
      ensureAll().then(function (m) {
        return m.reader.decodeImageFile(f).then(function (dec) {
          if (!dec.ok) { m.review.stopForError(mount, dec.error, 'file', { onPickFile: function () { fileIn.click(); } }); return; }
          return m.review.detectQr(dec.imageData, null).then(function (qr) {
            if (!qr || !qr.data) { m.review.stopForError(mount, 'missing_corners', 'file', { onPickFile: function () { fileIn.click(); } }); return; }
            return runRead(m, qr.data, dec.frame, qr.corners, 'file');
          });
        });
      }).catch(function () {
        if (window.MBSheetReview) window.MBSheetReview.stopForError(mount, 'load_failed', 'file', {});
      }).finally(function () { fileIn.value = ''; });
    });
    if (camBtn && video) camBtn.addEventListener('click', function () {
      if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) return;
      ensureAll().then(function (m) {
        return navigator.mediaDevices.getUserMedia({ video: { facingMode: { ideal: 'environment' } }, audio: false }).then(function (s) {
          stream = s; video.srcObject = s; video.hidden = false; if (stopBtn) stopBtn.hidden = false;
          return video.play();
        }).then(function () {
          var tick = function () {
            if (!stream) return;
            timer = setTimeout(tick, 250);
            if (video.readyState < 2) return;
            var cap = captureStreamFrame(video, m.reader);
            if (!cap) return;
            m.review.detectQr(cap.imageData, null).then(function (qr) {
              if (!qr || !qr.data) return;
              runRead(m, qr.data, cap.frame, qr.corners, 'camera');
            });
          };
          tick();
        }).catch(function (e) {
          var n = e && e.name;
          m.review.stopForError(mount, (n === 'NotAllowedError' || n === 'SecurityError') ? 'nocam_denied' : 'nocam_none', 'camera', {
            onPickFile: fileIn ? function () { fileIn.click(); } : null,
          });
        });
      });
    });
    if (stopBtn) stopBtn.addEventListener('click', clearEntry);
    if (form) form.addEventListener('submit', function () { if (window.MBSheetReview) window.MBSheetReview.clearCanvases(form); });
    document.addEventListener('visibilitychange', function () { if (document.hidden) clearEntry(); });
    window.addEventListener('pagehide', dispose);
    window.addEventListener('beforeunload', dispose);
  }

  // Pile check-in mode (/office/sheets/check-in).
  var pileRoot = document.querySelector('[data-pile-checkin]');
  if (pileRoot) {
    var pBase = pileRoot.dataset.sheetsBase;
    var pFile = pileRoot.querySelector('[data-pile-file]');
    var pCam = pileRoot.querySelector('[data-pile-camera]');
    var pStop = pileRoot.querySelector('[data-pile-stop]');
    var pVideo = pileRoot.querySelector('[data-pile-video]');
    var qMount = pileRoot.querySelector('[data-pile-queue]');
    var rMount = pileRoot.querySelector('[data-pile-review]');
    var pStream = null, pTimer = 0, queue = null, lastCode = '', lastAt = 0;

    function stopCam() {
      if (pTimer) { clearTimeout(pTimer); pTimer = 0; }
      if (pStream) { pStream.getTracks().forEach(function (tr) { tr.stop(); }); pStream = null; }
      if (pVideo) { pVideo.srcObject = null; pVideo.hidden = true; }
      if (pStop) pStop.hidden = true;
    }
    function wipeAll() {
      stopCam();
      if (queue) queue.clear();
      if (rMount && window.MBSheetReview) { window.MBSheetReview.clearCanvases(rMount); rMount.replaceChildren(); }
      if (qMount) qMount.replaceChildren();
    }
    function openItem(m, id) {
      var item = queue.find(id);
      if (!item || !item.reading) return;
      m.review.mountReview(rMount, {
        reading: item.reading, entry: item.entry, sheetsBase: pBase, mode: 'review',
        onDrop: function () { queue.remove(id); refreshQueue(m); },
        onSaved: function () { queue.markSaved(id); refreshQueue(m); },
        onFailed: function () { queue.markFailed(id); refreshQueue(m); },
        onNext: function () {
          var next = queue.nextUnconfirmed(id);
          if (next) openItem(m, next.sheet.id);
          else { rMount.replaceChildren(); refreshQueue(m); }
        },
      });
    }
    function refreshQueue(m) {
      m.review.renderPileQueue(qMount, queue, {
        onOpen: function (id) { openItem(m, id); },
        onRemove: function (id) { queue.remove(id); refreshQueue(m); },
      });
    }
    function handlePileCode(m, code, frame, qrCorners, source) {
      queue = queue || new m.reader.PileQueue();
      var tr = m.review.readStrings();
      return fetch(pBase + '/resolve', {
        method: 'POST', credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code: code, include_entry: true }),
      }).then(function (r) {
        if (r.status === 404) { m.review.stopForError(rMount, 'unknown', source, { t: tr }); return null; }
        if (!r.ok) throw new Error('resolve');
        return r.json();
      }).then(function (data) {
        if (!data) return;
        if (data.form) {
          var isSlip = data.form.kind === 'behaviour_slip';
          m.review.showStopCard(rMount, {
            code: data.form.kind, t: tr,
            title: tr[isSlip ? 'paper-photo-slip-title' : 'paper-photo-request-title'],
            body: m.review.fmt(tr[isSlip ? 'paper-photo-slip-body' : 'paper-photo-request-body'], { teacher: data.form.teacher || '' }),
            linkHref: data.form_url, linkLabel: tr['paper-photo-open-form'],
          });
          return;
        }
        if (!data.sheet || !data.entry) return;
        var sh = data.sheet, entry = data.entry, pageNum = data.page || 1;
        if (sh.layout > m.reader.SUPPORTED_MAX_LAYOUT) { m.review.stopForError(rMount, 'layout_new', source, { t: tr, manualHref: data.entry_url }); return; }
        return fetch(pBase + '/check-in.json', {
          method: 'POST', credentials: 'same-origin',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ code: code }),
        }).then(function (r) { if (!r.ok) throw new Error('checkin'); return r.json(); }).then(function () {
          var printed = entry.printed_students || [];
          var pageSize = entry.page_size || printed.length || 20;
          var pupilCount = sh.kind === 'availability' ? 7 : Math.min(pageSize, Math.max(0, printed.length - (pageNum - 1) * pageSize));
          var out = m.reader.readSheet(sh.kind, frame, qrCorners || [], m.layout, {
            dayCount: sh.kind === 'attendance' ? (entry.sessions || []).length : 1,
            pupilCount: pupilCount, pageNumber: pageNum,
            printedStudents: printed, sessionIds: (entry.sessions || []).map(function (s) { return s.id; }), extractCrops: true,
          });
          if (!out.ok) {
            m.review.showStopCard(rMount, { code: out.error, body: tr['paper-photo-check-in-only-code'], t: tr });
            return;
          }
          var reading = { sheetId: sh.id, number: sh.number, kind: sh.kind, layout: sh.layout, totalPages: sh.pages || 1, pages: {}, createdAtMs: Date.now() };
          reading.pages[pageNum] = out.page;
          var pending = out.page.answers.filter(function (a) { return !a.confirmed; }).length;
          var hw = Object.keys(out.page.handwritingCrops || {}).length;
          queue.addOrUpdate({ sheet: sh, entry: entry, reading: reading, pendingCount: pending, handwritingCount: hw, state: queue.stateFor(pending, hw) });
          refreshQueue(m);
          if (source === 'file') m.review.showStopCard(rMount, { code: 'next', body: tr['paper-photo-pile-next'], t: tr });
        });
      }).catch(function () {
        m.review.stopForError(rMount, navigator.onLine ? 'reading_error' : 'offline', source, { t: tr });
      });
    }
    if (pFile) pFile.addEventListener('change', function () {
      var f = pFile.files && pFile.files[0];
      if (!f) return;
      ensureAll().then(function (m) {
        return m.reader.decodeImageFile(f).then(function (dec) {
          if (!dec.ok) { m.review.stopForError(rMount, dec.error, 'file', {}); return; }
          return m.review.detectQr(dec.imageData, null).then(function (qr) {
            if (!qr || !qr.data) { m.review.stopForError(rMount, 'missing_corners', 'file', {}); return; }
            return handlePileCode(m, qr.data, dec.frame, qr.corners, 'file');
          });
        });
      }).finally(function () { pFile.value = ''; });
    });
    if (pCam && pVideo) pCam.addEventListener('click', function () {
      if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) return;
      ensureAll().then(function (m) {
        return navigator.mediaDevices.getUserMedia({ video: { facingMode: { ideal: 'environment' } }, audio: false }).then(function (s) {
          pStream = s; pVideo.srcObject = s; pVideo.hidden = false; if (pStop) pStop.hidden = false;
          return pVideo.play();
        }).then(function () {
          var tick = function () {
            if (!pStream) return;
            pTimer = setTimeout(tick, 250);
            if (pVideo.readyState < 2) return;
            var cap = captureStreamFrame(pVideo, m.reader);
            if (!cap) return;
            m.review.detectQr(cap.imageData, null).then(function (qr) {
              if (!qr || !qr.data) return;
              var now = Date.now();
              if (qr.data === lastCode && now - lastAt < 4000) return;
              lastCode = qr.data; lastAt = now;
              handlePileCode(m, qr.data, cap.frame, qr.corners, 'camera');
            });
          };
          tick();
        }).catch(function () { m.review.stopForError(rMount, 'nocam_denied', 'camera', {}); });
      });
    });
    if (pStop) pStop.addEventListener('click', stopCam);
    document.addEventListener('visibilitychange', function () { if (document.hidden) stopCam(); });
    window.addEventListener('pagehide', wipeAll);
    window.addEventListener('beforeunload', wipeAll);
  }
})();
