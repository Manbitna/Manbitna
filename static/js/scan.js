// The card scanner of the web (027 FR-014–FR-023). Finds a QR in the camera frame and posts only its text;
// frames never leave the page and are never kept (FR-017). A scan needs the connection and is never queued:
// offline shows a message and the card must be shown again (FR-018). After a timeout the same scan_id is
// sent again, so the server answers with what it stored and nothing is recorded twice.
(function () {
  'use strict';
  var root = document.querySelector('[data-scan]');
  if (!root) return;
  var q = function (s) { return root.querySelector(s); };
  var video = q('[data-scan-video]'), card = q('[data-scan-placeholder]');
  var startBtn = q('[data-scan-start]'), stopBtn = q('[data-scan-stop]');
  var cameraWrap = q('[data-scan-camera-wrap]'), camera = q('[data-scan-camera]');
  var slot = q('[data-scan-result]'), status = q('[data-scan-status]'), sound = q('[data-scan-sound]'), soundLabel = q('[data-scan-sound-label]');
  if (!video || !startBtn) return;
  var t = root.dataset;
  var stream = null, detector = null, decoder = null, timer = 0, canvas = null, audio = null;
  var busy = false, paused = false, lastCode = '', lastAt = 0, pendingCode = null;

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
    } catch (e) { /* the sound is optional */ }
  }

  function live(on) { video.hidden = !on; if (card) card.hidden = on; }
  function net(on) {
    if (!status) return;
    status.dataset.state = on ? 'online' : 'offline';
    status.querySelector('[data-scan-online]').textContent = on ? t.tOnline : t.tOfflineState;
    status.querySelector('use').setAttribute('href', on ? '#i-circle-check' : '#i-wifi-off');
  }

  function stop(message) {
    clearTimeout(timer);
    if (stream) stream.getTracks().forEach(function (tr) { tr.stop(); });
    stream = null; video.srcObject = null;
    live(false); stopBtn.hidden = true; startBtn.hidden = false;
    if (message) say(message);
  }

  function loadDecoder() {
    if (window.MBQrDecode) return Promise.resolve(window.MBQrDecode);
    return new Promise(function (resolve, reject) {
      var s = document.createElement('script');
      var nonce = document.querySelector('script[nonce]');
      if (nonce) s.setAttribute('nonce', nonce.nonce || nonce.getAttribute('nonce'));
      s.src = '/js/vendor/qr-decode.js';
      s.onload = function () { window.MBQrDecode ? resolve(window.MBQrDecode) : reject(); };
      s.onerror = reject;
      document.head.appendChild(s);
    });
  }

  function read() {
    if (detector) {
      return detector.detect(video).then(function (r) { return r.length ? r[0].rawValue : ''; });
    }
    var w = Math.min(video.videoWidth, 640), h = Math.round(w * video.videoHeight / video.videoWidth);
    if (!w || !h) return Promise.resolve('');
    canvas = canvas || document.createElement('canvas');
    canvas.width = w; canvas.height = h;
    var ctx = canvas.getContext('2d', { willReadFrequently: true });
    ctx.drawImage(video, 0, 0, w, h);
    return Promise.resolve(decoder(ctx.getImageData(0, 0, w, h)) || '');
  }

  function tick() {
    if (!stream) return;
    timer = setTimeout(tick, 150);
    if (busy || paused || video.readyState < 2) return;
    read().then(function (code) {
      if (!code || busy || paused || !stream) return;
      var now = Date.now();
      // A card held in the frame is one scan, not many (FR-021).
      if (code === lastCode && now - lastAt < 4000) { lastAt = now; return; }
      lastCode = code; lastAt = now;
      if (!navigator.onLine) { say(t.tOffline); return; }
      // A paper sheet's code is a link: the office's scanner opens it, on this site (061 FR-053).
      var sheet = /\/p\/[A-Za-z0-9_-]{47}$/.exec(code);
      if (sheet && /\/office\/scan$/.test(root.dataset.post)) { stop(); location.assign(sheet[0]); return; }
      submit(code, '', uuid());
    }).catch(function () { /* a frame that cannot be read is skipped */ });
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
    }).then(function (html) {
      pendingCode = null;
      show(html, code);
    }).catch(function (e) {
      clearTimeout(to);
      if (e === 0) { busy = false; return; }
      // Unknown outcome: keep the card and the same scan_id, say so, and ask again before anything new.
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
      // Escape counts as dismissing: nothing is recorded (FR-020).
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
    // The permission is asked here, on the press of the button, not on load (FR-017).
    navigator.mediaDevices.getUserMedia({ video: video_, audio: false }).then(function (s) {
      stream = s; video.srcObject = s;
      return video.play();
    }).then(function () {
      live(true); stopBtn.hidden = false; startBtn.hidden = true;
      paused = false; busy = false; slot.replaceChildren();
      cameras();
      if ('BarcodeDetector' in window) {
        detector = new BarcodeDetector({ formats: ['qr_code'] });
        tick();
      } else {
        return loadDecoder().then(function (d) { decoder = d; tick(); });
      }
    }).catch(function (e) {
      stop();
      var name = e && e.name;
      say(name === 'NotAllowedError' || name === 'SecurityError' ? t.tDenied
        : name === 'NotReadableError' || name === 'NotFoundError' || name === 'OverconstrainedError' ? t.tBusy : t.tUnsupported);
    });
  }

  startBtn.addEventListener('click', start);
  stopBtn.addEventListener('click', function () { stop(t.tStopped); });
  camera.addEventListener('change', function () { stop(); start(); });
  // Leaving the page or the tab ends capture (FR-017); coming back needs the button again.
  document.addEventListener('visibilitychange', function () { if (document.hidden) stop(); });
  window.addEventListener('pagehide', function () { stop(); });
  window.addEventListener('offline', function () { net(false); });
  window.addEventListener('online', function () { net(true); });
  if (!navigator.onLine) net(false);
  if (sound) sound.addEventListener('click', function () {
    var on = sound.getAttribute('aria-pressed') !== 'true';
    sound.setAttribute('aria-pressed', on ? 'true' : 'false');
    if (soundLabel) soundLabel.textContent = on ? t.tSoundOn : t.tSoundOff;
  });
})();
