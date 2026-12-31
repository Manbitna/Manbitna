// Tiny lazy loader for photo reading on sheet entry screens and pile check-in (feature 063, <= 3 KB gzip).
// Loads sheet-review.js, sheet-reader.js, qr-decode.js (as needed), and layout_v1.json on first interaction.
(function () {
  'use strict';

  var loaded = null;
  function loadScript(src) {
    return new Promise(function (resolve, reject) {
      var s = document.createElement('script');
      var nonce = document.querySelector('script[nonce]');
      if (nonce) s.setAttribute('nonce', nonce.nonce || nonce.getAttribute('nonce'));
      s.src = src; s.onload = resolve; s.onerror = reject;
      document.head.appendChild(s);
    });
  }

  function ensureAll() {
    if (loaded) return loaded;
    loaded = (window.MBSheetReview ? Promise.resolve() : loadScript('/js/sheet-review.js'))
      .then(function () { return window.MBSheetReview.ensureReader(); })
      .catch(function (e) { loaded = null; throw e; });
    return loaded;
  }

  function bind(root, flag, fileSel, camSel, initName) {
    if (!root) return;
    var fileIn = root.querySelector(fileSel);
    var camBtn = root.querySelector(camSel);
    if (fileIn) fileIn.addEventListener('change', function () {
      if (root[flag]) return;
      var f = fileIn.files && fileIn.files[0];
      fileIn.value = '';
      if (!f) return;
      ensureAll().then(function () {
        window.MBSheetReview[initName](root, { file: f });
      }).catch(function () {});
    });
    if (camBtn) camBtn.addEventListener('click', function () {
      if (root[flag] || !navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) return;
      ensureAll().then(function () {
        window.MBSheetReview[initName](root, { camera: true });
      }).catch(function () {});
    });
  }

  bind(document.querySelector('[data-sheet-entry]'), '_mbSheetInit', '[data-se-file]', '[data-se-camera]', 'initEntry');
  bind(document.querySelector('[data-pile-checkin]'), '_mbPileInit', '[data-pile-file]', '[data-pile-camera]', 'initPile');
})();
