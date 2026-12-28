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
})();
