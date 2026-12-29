/* 009 FR-035: a form with a missing or unreadable field is not sent. forms.js adds this file while the
   page loads, outside the page's script budget, like the scanner's decoder. */
(() => {
  'use strict';

  // `novalidate` forms too: the attribute stays for the no-script page, where the server answers. On
  // the capture phase, so htmx and the form's own listeners never see a refused send.
  const filled = (form, name) => [...form.querySelectorAll(`[name="${name}"]`)]
    .some((f) => (/^(checkbox|radio)$/.test(f.type) ? f.checked : f.value.trim() !== ''));
  // data-needs="a b": required only once one of data-given="c d" is filled.
  const conditions = (form) => form.querySelectorAll('[data-needs]').forEach((box) => {
    const on = box.dataset.given.split(' ').some((name) => filled(form, name));
    for (const name of box.dataset.needs.split(' ')) {
      form.querySelectorAll(`[name="${name}"], [id="${name}"]`).forEach((f) => (f.required = on));
    }
  });
  // data-one-of="a b": one of them must be filled.
  const oneOf = (form) => form.querySelectorAll('[data-one-of]').forEach((box) => {
    const [first, ...others] = box.dataset.oneOf.split(' ');
    const input = form.querySelector(`[name="${first}"]`);
    if (input) input.required = !others.some((name) => filled(form, name));
  });
  document.addEventListener('submit', (e) => {
    const form = e.target;
    const by = e.submitter;
    if (form.getAttribute('method')?.toLowerCase() !== 'post' || by?.formNoValidate || by?.getAttribute('formmethod') === 'get') return;
    conditions(form);
    oneOf(form);
    if (form.checkValidity()) return;
    e.preventDefault();
    e.stopImmediatePropagation();
  }, true);

  // The school's language, not the browser's, under the field.
  const holder = (f) => f.closest('.field, fieldset.radios, .check') || f.parentElement;
  let focusing = false;
  document.addEventListener('invalid', (e) => {
    const words = document.documentElement.dataset;
    const f = e.target;
    if (!words.msgRequired) return;
    e.preventDefault();
    const box = holder(f);
    let note = box.querySelector(':scope > .fmsg[data-client]');
    if (!note) {
      box.querySelector(':scope > .fmsg[data-kind="error"]')?.remove();
      note = document.createElement('p');
      note.className = 'fmsg';
      // The form doing its job: not a problem to report (032 FR-037).
      note.setAttribute('data-report-managed', '');
      note.setAttribute('data-client', '');
      note.dataset.kind = 'error';
      note.setAttribute('role', 'alert');
      box.append(note);
    }
    note.textContent = f.validity.valueMissing ? words.msgRequired : f.validity.customError ? f.validationMessage : words.msgFormat;
    box.dataset.invalid = 'true';
    f.setAttribute('aria-invalid', 'true');
    for (let d = f.closest('details'); d; d = d.parentElement.closest('details')) d.open = true;
    if (!focusing) {
      focusing = true;
      f.focus();
      setTimeout(() => (focusing = false)); // not a microtask: one runs between two events
    }
  }, true);
  const corrected = (e) => {
    const box = holder(e.target);
    const note = box?.querySelector(':scope > .fmsg[data-client]');
    if (!note) return;
    note.remove();
    delete box.dataset.invalid;
    box.querySelectorAll('[aria-invalid]').forEach((f) => f.removeAttribute('aria-invalid'));
  };
  document.addEventListener('input', corrected);
  document.addEventListener('change', corrected);

  const fmt = (n, style) => {
    try {
      return new Intl.NumberFormat(style === 'arab' ? 'ar-u-nu-arab' : 'en-u-nu-latn').format(n);
    } catch (_) {
      return String(n);
    }
  };

  // File picker (#41): shows the chosen file's name and size (LTR isolates) and checks the type
  // (accept) and the size (data-max-bytes) before upload. A refused file is dropped from the input.
  // The server validates again; this only saves a round trip.
  const accepts = (file, accept) => {
    const tokens = accept.toLowerCase().split(',').map((s) => s.trim()).filter(Boolean);
    if (!tokens.length) return true;
    const name = file.name.toLowerCase();
    const type = (file.type || '').toLowerCase();
    const mimes = tokens.filter((t) => !t.startsWith('.'));
    return tokens.some((t) => {
      if (t.startsWith('.')) return name.endsWith(t);
      if (t.endsWith('/*')) return type.startsWith(t.slice(0, -1));
      return type === t;
    }) || (!type && mimes.length === tokens.length); // an unknown type is left to the server
  };

  const sizeText = (bytes, style) => {
    const kb = bytes >= 1048576 ? 0 : 1;
    const unit = kb ? 'kilobyte' : 'megabyte';
    const value = kb ? Math.max(bytes / 1024, 0.1) : bytes / 1048576;
    const lang = document.documentElement.lang || 'ar';
    try {
      return new Intl.NumberFormat(lang + '-u-nu-' + (style === 'arab' ? 'arab' : 'latn'), {
        style: 'unit', unit, unitDisplay: 'short', maximumFractionDigits: 1,
      }).format(value);
    } catch (_) {
      return fmt(Math.round(value * 10) / 10, style);
    }
  };

  const showFile = (input, file) => {
    const field = input.closest('.filepick');
    const out = field && field.querySelector('.filepick-name');
    if (!out) return;
    out.textContent = '';
    if (!file) {
      out.textContent = out.dataset.empty || '';
      return;
    }
    const name = document.createElement('bdi');
    name.className = 'ltr filepick-file';
    name.textContent = file.name;
    const size = document.createElement('bdi');
    size.className = 'ltr filepick-size';
    size.textContent = sizeText(file.size, input.dataset.digitsStyle);
    out.append(name, ' ', size);
  };

  // `message` is the error text, or null to clear the error (an empty text still marks the error).
  const fileError = (input, message) => {
    const field = input.closest('.filepick');
    if (!field) return;
    const box = document.getElementById(input.id + '-error');
    const help = document.getElementById(input.id + '-help');
    const bad = message !== null;
    field.dataset.state = bad ? 'error' : input.files && input.files.length ? 'chosen' : 'rest';
    if (bad) field.dataset.invalid = 'true';
    else delete field.dataset.invalid;
    if (box) {
      const text = box.querySelector('span');
      if (text) text.textContent = message;
      box.hidden = !bad;
    }
    if (bad) input.setAttribute('aria-invalid', 'true');
    else input.removeAttribute('aria-invalid');
    const ids = [help && help.id, bad && box && box.id].filter(Boolean).join(' ');
    if (ids) input.setAttribute('aria-describedby', ids);
    else input.removeAttribute('aria-describedby');
  };

  document.addEventListener('change', (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement) || !t.matches('[data-filepick]')) return;
    const file = t.files && t.files[0];
    if (!file) {
      showFile(t, null);
      fileError(t, null);
      return;
    }
    const wrongType = !accepts(file, t.getAttribute('accept') || '');
    const tooBig = !!t.dataset.maxBytes && file.size > Number(t.dataset.maxBytes);
    if (wrongType || tooBig) {
      // Refused: nothing is uploaded, and the field goes back to empty with the message.
      t.value = '';
      showFile(t, null);
      fileError(t, (wrongType ? t.dataset.typeError : t.dataset.sizeError) || '');
      return;
    }
    showFile(t, file);
    fileError(t, null);
  });
})();
