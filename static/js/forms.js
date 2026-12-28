/* Manbitna forms island (feature 009 T031-T048). No dependencies, no build step.
   Every behaviour is an enhancement: the markup works without it.
   - Digits: Arabic-Indic (U+0660-0669) and Persian (U+06F0-06F9) digits typed into number,
     amount and code fields are stored as ASCII.
   - One-time code (#6): paste fills the field, the current box is highlighted, the form submits
     when six digits are in.
   - Text area (#5): a character counter from 80% of the limit.
   - Checkbox (#10): data-indeterminate also sets the DOM property.
   - Search (#7): the clear button shows when the field is not empty.
   - Buttons (#1): aria-disabled and aria-busy buttons ignore activation (they stay focusable).
   - Forms that record something (data-once) send once until the page is shown again.
   - File picker (#41): shows the chosen file's name and size (LTR isolates) and checks the type
     (accept) and the size (data-max-bytes) before upload. A refused file is dropped from the input.
     The server validates again; this only saves a round trip. */
(() => {
  'use strict';

  const ASCII = (s) =>
    s.replace(/[٠-٩۰-۹]/g, (c) => String(c.charCodeAt(0) & 15));
  const onlyDigits = (s) => ASCII(s).replace(/\D/g, '');

  // Cancel an older search as soon as the user edits, before the debounce for the new query.
  // hx-sync replaces requests when they start; without this, a slow old answer can arrive
  // during the debounce and briefly overwrite the newer query's results.
  document.addEventListener('input', (event) => {
    for (let node = event.target; node instanceof Element; node = node.parentElement) {
      if (node.hasAttribute('hx-get') && (node.getAttribute('hx-trigger') || '').includes('input')) {
        window.htmx?.trigger(node, 'htmx:abort');
      }
    }
  }, true);

  const fmt = (n, style) => {
    try {
      return new Intl.NumberFormat(style === 'arab' ? 'ar-u-nu-arab' : 'en-u-nu-latn').format(n);
    } catch (_) {
      return String(n);
    }
  };

  const setValue = (input, value) => {
    if (input.value === value) return;
    const at = input.selectionStart;
    const delta = value.length - input.value.length;
    input.value = value;
    if (at !== null) input.setSelectionRange(Math.max(0, at + delta), Math.max(0, at + delta));
  };

  // 009 FR-030: a form with a missing or unreadable field is not sent, `novalidate` or not (that
  // attribute stays for the no-script page, where the server answers). Registered first, so no other
  // submit listener (htmx, send-once) sees a refused form.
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
      queueMicrotask(() => (focusing = false));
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

  // Digits in number and amount fields.
  document.addEventListener('input', (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement) || !t.matches('[data-digits]')) return;
    setValue(t, ASCII(t.value).replace(/[^0-9.,\s-]/g, ''));
  });

  // One-time code.
  const pos = (input) => {
    const boxes = input.closest('.code-boxes');
    if (boxes) boxes.dataset.pos = String(Math.min(input.value.length, 5));
  };

  const codes = () => document.querySelectorAll('input[data-code]');

  const resend = document.querySelector('button[data-resend-wait]');
  if (resend) {
    resend.disabled = true;
    setTimeout(() => {
      resend.disabled = false;
      document.getElementById('resend-wait')?.remove();
      resend.removeAttribute('aria-describedby');
    }, Number(resend.dataset.resendWait) * 1000);
  }

  document.addEventListener('input', (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement) || !t.matches('[data-code]')) return;
    t.value = onlyDigits(t.value).slice(0, 6);
    pos(t);
    if (t.value.length === 6 && t.dataset.autosubmit && t.form && t.form.requestSubmit) {
      t.form.requestSubmit();
    }
  });

  document.addEventListener('paste', (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement) || !t.matches('[data-code]')) return;
    e.preventDefault();
    const text = (e.clipboardData && e.clipboardData.getData('text')) || '';
    t.value = onlyDigits(text).slice(0, 6);
    pos(t);
    t.dispatchEvent(new Event('input', { bubbles: true }));
  });

  document.addEventListener('keyup', (e) => {
    const t = e.target;
    if (t instanceof HTMLInputElement && t.matches('[data-code]')) pos(t);
  });

  document.addEventListener('focusin', (e) => {
    const t = e.target;
    if (t instanceof HTMLInputElement && t.matches('[data-code]')) pos(t);
  });

  // Text area counter.
  const count = (area) => {
    const out = document.querySelector('[data-count="' + area.name + '"]');
    const max = Number(area.dataset.max);
    if (!out || !max) return;
    const n = area.value.length;
    out.hidden = !('countAlways' in area.dataset) && n < max * 0.8;
    // An LTR isolate, so "94 / 100" does not flip inside right-to-left text.
    out.textContent = '⁦' + fmt(n, area.dataset.digitsStyle) + ' / ' + fmt(max, area.dataset.digitsStyle) + '⁩';
  };

  document.addEventListener('input', (e) => {
    const t = e.target;
    if (t instanceof HTMLTextAreaElement && t.dataset.max) count(t);
  });

  // File picker (#41).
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

  // Search clear button.
  const syncClear = (input) => {
    const btn = input.parentElement && input.parentElement.querySelector('.search-clear');
    if (btn) btn.hidden = input.value === '';
  };

  document.addEventListener('input', (e) => {
    const t = e.target;
    if (t instanceof HTMLInputElement && t.classList.contains('search-input')) syncClear(t);
  });

  document.addEventListener('click', (e) => {
    const t = e.target instanceof Element ? e.target : null;
    if (!t) return;
    const clear = t.closest('.search-clear');
    if (clear) {
      const input = document.getElementById(clear.dataset.clear);
      if (input) {
        input.value = '';
        syncClear(input);
        input.dispatchEvent(new Event('input', { bubbles: true }));
        input.focus();
      }
      return;
    }
    // aria-disabled and aria-busy buttons stay focusable but do nothing.
    const btn = t.closest('.btn');
    if (btn && (btn.getAttribute('aria-disabled') === 'true' || btn.getAttribute('aria-busy') === 'true')) {
      e.preventDefault();
      e.stopImmediatePropagation();
    }
  }, true);

  document.addEventListener('submit', (e) => {
    const form = e.target;
    if (!form.matches('form[data-ops-submit]')) return;
    if (form.dataset.submitting) { e.preventDefault(); return; }
    form.dataset.submitting = 'true';
    form.querySelector('[type="submit"]').setAttribute('aria-busy', 'true');
    form.querySelector('[data-submit-status]').hidden = false;
  });
  // data-once: one send until the page shows again; a GET button (a preview) is no send (044 SC-006).
  document.addEventListener('submit', (e) => {
    const form = e.target;
    if (!form.matches('form[data-once]') || e.submitter?.getAttribute('formmethod') === 'get') return;
    if (form.dataset.sent) e.preventDefault();
    form.dataset.sent = 'true';
  });
  window.addEventListener('pageshow', () => {
    document.querySelectorAll('form[data-once]').forEach((form) => delete form.dataset.sent);
    document.querySelectorAll('form[data-ops-submit]').forEach((form) => {
      delete form.dataset.submitting;
      form.querySelector('[type="submit"]').removeAttribute('aria-busy');
      form.querySelector('[data-submit-status]').hidden = true;
    });
  });

  const init = () => {
    document.querySelectorAll('input[data-indeterminate]').forEach((i) => {
      i.indeterminate = true;
    });
    document.querySelectorAll('textarea[data-max]').forEach(count);
    document.querySelectorAll('.search-input').forEach(syncClear);
    codes().forEach(pos);
  };

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
